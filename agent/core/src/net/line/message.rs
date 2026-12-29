//! A message on a stream of its own: said in one go, and answered later,
//! while whoever said it goes on.

use std::io;
use std::time::Duration;

use iroh::endpoint::RecvStream;
use tokio::time::timeout;

use super::{
    about::{self, framed, About, No, NoTalk},
    held::{gone, Held},
    runtime,
};

impl Held {
    /// Says `body` behind what it is `about`. All that comes back, `most`
    /// bytes behind the yes at most, goes to `heard`, which must not block;
    /// the line ending is a no, too.
    pub fn tell(
        &self,
        about: &About,
        body: &[u8],
        most: usize,
        within: Duration,
        heard: impl FnOnce(Result<Vec<u8>, NoTalk>) + Send + 'static,
    ) -> io::Result<()> {
        if self.whole_link() || !about.fits() {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        let text = [&framed(about)?, body].concat();
        let connection = &self.connection;
        let mut cut = self.here.cut.subscribe();
        runtime().map_err(io::Error::other)?.block_on(async move {
            let open = timeout(within, connection.open_bi()).await;
            let (mut tx, rx) = open.map_err(|_| io::ErrorKind::TimedOut)?.map_err(gone)?;
            let said = timeout(within, tx.write_all(&text)).await;
            if !matches!(said, Ok(Ok(()))) {
                // Half of it must not look like the whole.
                let _ = tx.reset(0u32.into());
                return match said {
                    Ok(Err(e)) => Err(gone(e)),
                    _ => Err(io::ErrorKind::TimedOut.into()),
                };
            }
            tx.finish().map_err(gone)?;
            tokio::spawn(async move {
                heard(tokio::select! {
                    biased;
                    // Also when nobody holds the line any more.
                    _ = cut.wait_for(|cut| *cut) => Err(NoTalk::silent("the line ended")),
                    all = all(rx, most) => all,
                });
            });
            Ok(())
        })
    }
}

async fn all(mut rx: RecvStream, most: usize) -> Result<Vec<u8>, NoTalk> {
    about::answered(&mut rx, &mut false).await?;
    rx.read_to_end(most).await.map_err(|e| NoTalk {
        no: Some(No::Other),
        why: e.to_string(),
    })
}
