mod message;

pub use message::{Request, Response};

use interprocess::local_socket::{GenericNamespaced, Name, ToNsName};
use serde::{Serialize, de::DeserializeOwned};
use std::{
    io,
    path::{Path, PathBuf},
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const VERSION: u8 = 1;
const MAX_SIZE: usize = 65536;

pub fn data_directory(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    std::fs::create_dir_all(path.as_ref())?;
    std::fs::canonicalize(path)
}

pub fn endpoint(directory: impl AsRef<Path>) -> io::Result<Name<'static>> {
    let directory = data_directory(directory)?;
    let name = format!("pluto-{:032x}", path_hash(&directory));
    name.to_ns_name::<GenericNamespaced>()
}

fn path_hash(path: &Path) -> u128 {
    let bytes = path.to_string_lossy();
    let mut first = 0xcbf29ce484222325_u64;
    let mut second = 0x84222325cbf29ce4_u64;
    for byte in bytes.as_bytes() {
        first = (first ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
        second = (second ^ u64::from(*byte).rotate_left(3)).wrapping_mul(0x100000001b3);
    }
    (u128::from(first) << 64) | u128::from(second)
}

pub async fn send(
    stream: &mut (impl AsyncWriteExt + Unpin),
    value: &impl Serialize,
) -> io::Result<()> {
    let data = serde_json::to_vec(&(VERSION, value))
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if data.len() > MAX_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Message too large",
        ));
    }
    stream.write_u32(data.len() as u32).await?;
    stream.write_all(&data).await
}

pub async fn receive<T: DeserializeOwned>(
    stream: &mut (impl AsyncReadExt + Unpin),
) -> io::Result<T> {
    let len = stream.read_u32().await? as usize;
    if len > MAX_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Message too large",
        ));
    }
    let mut data = vec![0; len];
    stream.read_exact(&mut data).await?;
    let (version, value): (u8, T) = serde_json::from_slice(&data)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    if version != VERSION {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Unsupported protocol version",
        ));
    }
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn framed_messages_do_not_overlap() {
        let mut bytes = Vec::new();
        send(&mut bytes, &Request::Hello).await.unwrap();
        let message = Response::Rejected {
            id: 7,
            message: "Ошибка".into(),
        };
        send(&mut bytes, &message).await.unwrap();
        let mut input = bytes.as_slice();
        assert!(matches!(
            receive::<Request>(&mut input).await.unwrap(),
            Request::Hello
        ));
        assert_eq!(receive::<Response>(&mut input).await.unwrap(), message);
        assert!(input.is_empty());
    }

    #[tokio::test]
    async fn rejects_invalid_frames() {
        let oversized = (MAX_SIZE as u32 + 1).to_be_bytes();
        for bytes in [
            oversized.as_slice(),
            b"\0\0\0\x0a[0,\"Hello\"]",
            b"\0\0\0\x0a[",
        ] {
            assert!(receive::<Request>(&mut &bytes[..]).await.is_err());
        }
    }

    #[test]
    fn endpoint_is_scoped_to_the_canonical_directory() {
        let parent = tempfile::tempdir().unwrap();
        let first = parent.path().join("first");
        let second = parent.path().join("second");
        let alias = first.join(".");
        assert_eq!(endpoint(&first).unwrap(), endpoint(&alias).unwrap());
        assert_ne!(endpoint(&first).unwrap(), endpoint(&second).unwrap());
    }
}
