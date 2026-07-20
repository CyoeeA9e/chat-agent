use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt};

use crate::error::Result;
use crate::protocol::{ClientFrame, ServerFrame};

pub async fn read_client_frame<R>(reader: &mut R) -> Result<Option<ClientFrame>>
where
    R: AsyncBufRead + Unpin,
{
    let mut line = String::new();
    let bytes = reader.read_line(&mut line).await?;

    if bytes == 0 {
        return Ok(None);
    }

    Ok(Some(serde_json::from_str(line.trim_end())?))
}

pub async fn write_client_frame<W>(writer: &mut W, frame: &ClientFrame) -> Result<()>
where
    W: AsyncWrite + Unpin,
{
    let mut line = serde_json::to_vec(frame)?;

    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await?;

    Ok(())
}

pub async fn read_server_frame<R>(reader: &mut R) -> Result<Option<ServerFrame>>
where
    R: AsyncBufRead + Unpin,
{
    let mut line = String::new();
    let bytes = reader.read_line(&mut line).await?;

    if bytes == 0 {
        return Ok(None);
    }

    Ok(Some(serde_json::from_str(line.trim_end())?))
}

pub async fn write_server_frame<W>(writer: &mut W, frame: &ServerFrame) -> Result<()>
where
    W: AsyncWrite + Unpin,
{
    let mut line = serde_json::to_vec(frame)?;

    line.push(b'\n');
    writer.write_all(&line).await?;
    writer.flush().await?;

    Ok(())
}
