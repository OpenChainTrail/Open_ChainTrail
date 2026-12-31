//! Several sources of one answer: the next is asked when the one before fails, or takes too
//! long ([`crate::bitcoin::FallbackBitcoin`], [`crate::account::FallbackAccount`]).

use futures_util::stream::{FuturesUnordered, StreamExt};

use crate::error::{ProviderError, Result};

/// How long a source may take before the next one is asked as well. mempool.space now and then
/// holds an answer back for 10 to 30 seconds while the other source gives the same one at once
/// (ADR-0113), and TronGrid suspends a caller for 30. Longer than a full line of requests
/// waiting for their turn at one host.
pub const PATIENCE: std::time::Duration = std::time::Duration::from_secs(5);

pub(crate) type Answer<'a, T> = std::pin::Pin<Box<dyn Future<Output = Result<T>> + Send + 'a>>;

/// Asks the first source of `order`, and the next one when that fails or lets [`PATIENCE`]
/// pass; the first answer is taken. `failed` is told of a source that gave no answer (with its
/// error), and of one that let its time pass while another one answered (without): it is to be
/// left alone for a while, for such spells last longer than one question, and each question
/// after it would wait as long again.
pub(crate) async fn first_answer<'a, T: Send>(
    order: Vec<usize>,
    call: impl Fn(usize) -> Answer<'a, T> + Send,
    failed: impl Fn(usize, Option<&ProviderError>) + Send,
) -> Result<T> {
    let mut left = order.into_iter();
    let mut asked = FuturesUnordered::new();
    let mut last_err = None;
    let mut one_more = true;
    let mut slow = Vec::new();
    let mut latest = None;
    loop {
        if one_more && let Some(i) = left.next() {
            latest = Some(i);
            let answer = call(i);
            asked.push(async move { (i, answer.await) });
        }
        one_more = false;
        if asked.is_empty() {
            return Err(last_err.expect("providers is non-empty"));
        }
        tokio::select! {
            biased;
            Some((i, answer)) = asked.next() => match answer {
                Ok(v) => {
                    for &s in slow.iter().filter(|s| **s != i) {
                        failed(s, None);
                    }
                    return Ok(v);
                }
                Err(e) if e.should_fall_back() => {
                    failed(i, Some(&e));
                    // One that does not offer this took no turn: the next is asked in its place.
                    one_more = asked.is_empty() || matches!(e, ProviderError::Unsupported(_));
                    // An answer such as "not found" says more than a failure after it.
                    if last_err.as_ref().is_none_or(|p: &ProviderError| p.tells() <= e.tells()) {
                        last_err = Some(e);
                    }
                }
                // "Not found" at the second source while the first is only slow: the
                // first may know better.
                Err(e) if asked.is_empty() => return Err(e),
                Err(e) => last_err = Some(e),
            },
            () = tokio::time::sleep(PATIENCE), if left.len() > 0 => {
                slow.extend(latest);
                one_more = true;
            }
        }
    }
}
