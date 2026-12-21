use interprocess::local_socket::{
    ListenerOptions,
    tokio::{Stream, prelude::*},
};
use pluto_client::Client;
use pluto_core::{Command, Mode, Phase, Settings, TimerState, Today};
use pluto_ipc::{Request, Response, endpoint, receive, send};
use std::{future::Future, sync::mpsc, thread, time::Duration};
use tokio::time::timeout;

const DEADLINE: Duration = Duration::from_secs(5);

fn state(mode: Mode) -> TimerState {
    TimerState {
        phase: Phase::Work,
        mode,
        duration_seconds: 1500,
        remaining_seconds: 1500,
        interval: 1,
        intervals: 4,
        settings: Settings::default(),
        today: Today::default(),
    }
}

fn mock_daemon<F, Fut>(script: F) -> (tempfile::TempDir, Client, thread::JoinHandle<()>)
where
    F: FnOnce(Stream) -> Fut + Send + 'static,
    Fut: Future<Output = ()>,
{
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().to_owned();
    let (ready, listening) = mpsc::channel();
    let server = thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async move {
                let listener = ListenerOptions::new()
                    .name(endpoint(&path).unwrap())
                    .create_tokio()
                    .unwrap();
                ready.send(()).unwrap();
                let mut stream = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
                assert!(matches!(request(&mut stream).await, Request::Hello));
                reply(&mut stream, Response::State(state(Mode::Ready))).await;
                script(stream).await;
            });
    });
    listening.recv_timeout(DEADLINE).unwrap();
    let client = Client::connect(directory.path()).unwrap();
    wait_for_mode(&client, Mode::Ready);
    (directory, client, server)
}

async fn request(stream: &mut Stream) -> Request {
    timeout(DEADLINE, receive(stream)).await.unwrap().unwrap()
}

async fn reply(stream: &mut Stream, response: Response) {
    timeout(DEADLINE, send(stream, &response))
        .await
        .unwrap()
        .unwrap();
}

async fn detach_id(stream: &mut Stream) -> u64 {
    match request(stream).await {
        Request::Detach { id } => id,
        other => panic!("expected Detach, received {other:?}"),
    }
}

async fn wait_for_close(stream: &mut Stream) {
    assert!(
        timeout(DEADLINE, receive::<Request>(stream))
            .await
            .unwrap()
            .is_err()
    );
}

fn wait_for_mode(client: &Client, expected: Mode) {
    let mut updates = client.subscribe();
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            timeout(DEADLINE, async {
                loop {
                    if updates
                        .borrow_and_update()
                        .as_ref()
                        .is_ok_and(|s| s.mode == expected)
                    {
                        break;
                    }
                    updates.changed().await.unwrap();
                }
            })
            .await
            .unwrap();
        });
}

#[test]
fn only_matching_detached_reply_completes_the_request() {
    let (release, released) = mpsc::channel();
    let (_directory, client, server) = mock_daemon(move |mut stream| async move {
        let command_id = match request(&mut stream).await {
            Request::Command {
                id,
                command: Command::Pause,
            } => id,
            other => panic!("expected preceding timer command, received {other:?}"),
        };
        let id = detach_id(&mut stream).await;
        assert_ne!(id, command_id);
        reply(&mut stream, Response::Detached { id: command_id }).await;
        reply(
            &mut stream,
            Response::Rejected {
                id,
                message: "Still connected".into(),
            },
        )
        .await;
        // This state is a barrier: the client has processed both preceding replies.
        reply(&mut stream, Response::State(state(Mode::Paused))).await;
        released.recv_timeout(DEADLINE).unwrap();
        reply(&mut stream, Response::Detached { id }).await;
        // Duplicate acknowledgements must not affect the live connection.
        reply(&mut stream, Response::Detached { id }).await;
        wait_for_close(&mut stream).await;
    });

    client.send(Command::Pause).unwrap();
    thread::scope(|scope| {
        let client = &client;
        let (done, completion) = mpsc::channel();
        scope.spawn(move || done.send(client.detach()).unwrap());
        wait_for_mode(client, Mode::Paused);
        assert!(matches!(
            completion.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        release.send(()).unwrap();
        completion.recv_timeout(DEADLINE).unwrap().unwrap();
    });
    drop(client);
    server.join().unwrap();
}

#[test]
fn concurrent_detach_requests_accept_replies_in_reverse_order() {
    let (first_seen, first_received) = mpsc::channel();
    let (release, released) = mpsc::channel();
    let (_directory, client, server) = mock_daemon(move |mut stream| async move {
        let first = detach_id(&mut stream).await;
        first_seen.send(()).unwrap();
        let second = detach_id(&mut stream).await;
        assert_ne!(first, second);
        reply(&mut stream, Response::Detached { id: second }).await;
        reply(&mut stream, Response::State(state(Mode::Paused))).await;
        released.recv_timeout(DEADLINE).unwrap();
        reply(&mut stream, Response::Detached { id: first }).await;
        wait_for_close(&mut stream).await;
    });

    thread::scope(|scope| {
        let client = &client;
        let (first_done, first_completion) = mpsc::channel();
        let (second_done, second_completion) = mpsc::channel();
        scope.spawn(move || first_done.send(client.detach()).unwrap());
        first_received.recv_timeout(DEADLINE).unwrap();
        scope.spawn(move || second_done.send(client.detach()).unwrap());
        wait_for_mode(client, Mode::Paused);
        second_completion.recv_timeout(DEADLINE).unwrap().unwrap();
        assert!(matches!(
            first_completion.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        release.send(()).unwrap();
        first_completion.recv_timeout(DEADLINE).unwrap().unwrap();
    });
    drop(client);
    server.join().unwrap();
}

#[test]
fn late_reply_after_timeout_does_not_confirm_a_retry() {
    let (release_late, late_released) = mpsc::channel();
    let (release_retry, retry_released) = mpsc::channel();
    let (_directory, client, server) = mock_daemon(move |mut stream| async move {
        let first = detach_id(&mut stream).await;
        late_released.recv_timeout(DEADLINE).unwrap();
        reply(&mut stream, Response::Detached { id: first }).await;
        reply(&mut stream, Response::State(state(Mode::Paused))).await;
        let retry = detach_id(&mut stream).await;
        assert_ne!(first, retry);
        reply(&mut stream, Response::Detached { id: first }).await;
        reply(&mut stream, Response::State(state(Mode::Ready))).await;
        retry_released.recv_timeout(DEADLINE).unwrap();
        reply(&mut stream, Response::Detached { id: retry }).await;
        wait_for_close(&mut stream).await;
    });

    assert_eq!(
        client.detach().unwrap_err().kind(),
        std::io::ErrorKind::TimedOut
    );
    release_late.send(()).unwrap();
    wait_for_mode(&client, Mode::Paused);
    thread::scope(|scope| {
        let client = &client;
        let (done, completion) = mpsc::channel();
        scope.spawn(move || done.send(client.detach()).unwrap());
        wait_for_mode(client, Mode::Ready);
        assert!(matches!(
            completion.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        release_retry.send(()).unwrap();
        completion.recv_timeout(DEADLINE).unwrap().unwrap();
    });
    drop(client);
    server.join().unwrap();
}
