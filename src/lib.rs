mod ffi;

use std::ffi::CStr;
use std::fmt;
use std::ptr;
use std::sync::Once;
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Error>;

static INIT: Once = Once::new();

fn init_runtime() {
    INIT.call_once(|| unsafe {
        ffi::NimMain();
    });
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    InvalidArgument,
    BufferTooSmall,
    Internal,
    Unknown(i32),
}

impl Status {
    fn from_raw(raw: i32) -> Self {
        match raw {
            ffi::FB_ERR_INVALID_ARGUMENT => Self::InvalidArgument,
            ffi::FB_ERR_BUFFER_TOO_SMALL => Self::BufferTooSmall,
            ffi::FB_ERR_INTERNAL => Self::Internal,
            other => Self::Unknown(other),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub status: Status,
    pub message: String,
}

impl Error {
    fn from_status(raw: i32) -> Self {
        init_runtime();
        let message = unsafe {
            let ptr = ffi::fb_last_error();
            if ptr.is_null() {
                String::new()
            } else {
                CStr::from_ptr(ptr).to_string_lossy().into_owned()
            }
        };

        Self {
            status: Status::from_raw(raw),
            message,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.message.is_empty() {
            write!(f, "{:?}", self.status)
        } else {
            write!(f, "{:?}: {}", self.status, self.message)
        }
    }
}

impl std::error::Error for Error {}

fn check(status: i32) -> Result<()> {
    if status == ffi::FB_OK {
        Ok(())
    } else {
        Err(Error::from_status(status))
    }
}

fn duration_to_ns(duration: Duration) -> Result<i64> {
    i64::try_from(duration.as_nanos()).map_err(|_| Error {
        status: Status::InvalidArgument,
        message: "duration is too large for FlowBrigade C ABI".to_string(),
    })
}

fn ns_to_duration(ns: i64) -> Duration {
    if ns <= 0 {
        Duration::ZERO
    } else {
        Duration::from_nanos(ns as u64)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimitDecision {
    pub allowed: bool,
    pub limit: i32,
    pub remaining: i32,
    pub retry_after: Duration,
    pub reset_after: Duration,
}

impl From<ffi::FbRateLimitResult> for RateLimitDecision {
    fn from(value: ffi::FbRateLimitResult) -> Self {
        Self {
            allowed: value.allowed != 0,
            limit: value.limit,
            remaining: value.remaining,
            retry_after: ns_to_duration(value.retry_after_ns),
            reset_after: ns_to_duration(value.reset_after_ns),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BulkheadDecision {
    pub allowed: bool,
    pub capacity: i32,
    pub in_use: i32,
    pub remaining: i32,
}

impl From<ffi::FbBulkheadResult> for BulkheadDecision {
    fn from(value: ffi::FbBulkheadResult) -> Self {
        Self {
            allowed: value.allowed != 0,
            capacity: value.capacity,
            in_use: value.in_use,
            remaining: value.remaining,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BudgetDecision {
    pub allowed: bool,
    pub limit: i64,
    pub used: i64,
    pub remaining: i64,
    pub cost: i64,
    pub retry_after: Duration,
    pub reset_after: Duration,
}

impl From<ffi::FbBudgetResult> for BudgetDecision {
    fn from(value: ffi::FbBudgetResult) -> Self {
        Self {
            allowed: value.allowed != 0,
            limit: value.limit,
            used: value.used,
            remaining: value.remaining,
            cost: value.cost,
            retry_after: ns_to_duration(value.retry_after_ns),
            reset_after: ns_to_duration(value.reset_after_ns),
        }
    }
}

pub fn abi_version() -> i32 {
    init_runtime();
    unsafe { ffi::fb_abi_version() }
}

pub fn abi_version_string() -> String {
    init_runtime();
    unsafe {
        let ptr = ffi::fb_abi_version_string();
        if ptr.is_null() {
            String::new()
        } else {
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

pub fn abi_supports(feature: &str) -> Result<bool> {
    init_runtime();
    let mut supported = 0;
    let status =
        unsafe { ffi::fb_abi_supports(feature.as_ptr().cast(), feature.len(), &mut supported) };
    check(status)?;
    Ok(supported != 0)
}

pub fn parse_duration(input: &str) -> Result<Duration> {
    init_runtime();
    let mut ns = 0_i64;
    let status = unsafe { ffi::fb_duration_parse(input.as_ptr().cast(), input.len(), &mut ns) };
    check(status)?;
    Ok(ns_to_duration(ns))
}

pub fn format_duration(duration: Duration) -> Result<String> {
    init_runtime();
    let ns = duration_to_ns(duration)?;
    let mut buf = vec![0_u8; 128];
    let mut out_len = 0_usize;
    let status =
        unsafe { ffi::fb_duration_format(ns, buf.as_mut_ptr().cast(), buf.len(), &mut out_len) };
    check(status)?;
    buf.truncate(out_len);
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jitter {
    None,
    Full,
    Equal,
    Decorrelated,
}

impl Jitter {
    fn raw(self) -> i32 {
        match self {
            Self::None => ffi::FB_NO_JITTER,
            Self::Full => ffi::FB_FULL_JITTER,
            Self::Equal => ffi::FB_EQUAL_JITTER,
            Self::Decorrelated => ffi::FB_DECORRELATED_JITTER,
        }
    }
}

pub struct BackoffPolicy {
    handle: ffi::FbBackoffPolicy,
}

impl BackoffPolicy {
    pub fn fixed(delay: Duration, jitter: Jitter) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        let status = unsafe {
            ffi::fb_fixed_backoff_create(duration_to_ns(delay)?, jitter.raw(), &mut handle)
        };
        check(status)?;
        Ok(Self { handle })
    }

    pub fn linear(
        initial: Duration,
        increment: Duration,
        max_delay: Duration,
        jitter: Jitter,
    ) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        let status = unsafe {
            ffi::fb_linear_backoff_create(
                duration_to_ns(initial)?,
                duration_to_ns(increment)?,
                duration_to_ns(max_delay)?,
                jitter.raw(),
                &mut handle,
            )
        };
        check(status)?;
        Ok(Self { handle })
    }

    pub fn exponential(
        initial: Duration,
        factor: f64,
        max_delay: Duration,
        jitter: Jitter,
    ) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        let status = unsafe {
            ffi::fb_exp_backoff_create(
                duration_to_ns(initial)?,
                factor,
                duration_to_ns(max_delay)?,
                jitter.raw(),
                &mut handle,
            )
        };
        check(status)?;
        Ok(Self { handle })
    }

    pub fn delay_for(&self, attempt: i32) -> Result<Duration> {
        init_runtime();
        let mut ns = 0_i64;
        let status = unsafe { ffi::fb_backoff_delay_for(self.handle, attempt, &mut ns) };
        check(status)?;
        Ok(ns_to_duration(ns))
    }
}

impl Drop for BackoffPolicy {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_backoff_destroy(self.handle);
        }
    }
}

pub struct TokenBucket {
    handle: ffi::FbTokenBucket,
}

impl TokenBucket {
    pub fn new(rate: i32, per: Duration, burst: i32) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        let status =
            unsafe { ffi::fb_token_bucket_create(rate, duration_to_ns(per)?, burst, &mut handle) };
        check(status)?;
        Ok(Self { handle })
    }

    pub fn inspect(&mut self, cost: i32) -> Result<RateLimitDecision> {
        let mut raw = ffi::FbRateLimitResult {
            allowed: 0,
            limit: 0,
            remaining: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        let status = unsafe { ffi::fb_token_bucket_inspect(self.handle, cost, &mut raw) };
        check(status)?;
        Ok(raw.into())
    }

    pub fn consume(&mut self, cost: i32) -> Result<RateLimitDecision> {
        let mut raw = ffi::FbRateLimitResult {
            allowed: 0,
            limit: 0,
            remaining: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        let status = unsafe { ffi::fb_token_bucket_consume(self.handle, cost, &mut raw) };
        check(status)?;
        Ok(raw.into())
    }

    pub fn reset(&mut self) -> Result<()> {
        check(unsafe { ffi::fb_token_bucket_reset(self.handle) })
    }

    pub fn available_tokens(&mut self) -> Result<i32> {
        let mut tokens = 0;
        check(unsafe { ffi::fb_token_bucket_available_tokens(self.handle, &mut tokens) })?;
        Ok(tokens)
    }
}

impl Drop for TokenBucket {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_token_bucket_destroy(self.handle);
        }
    }
}

pub struct FixedWindow {
    handle: ffi::FbFixedWindow,
}

impl FixedWindow {
    pub fn new(limit: i32, per: Duration) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        let status =
            unsafe { ffi::fb_fixed_window_create(limit, duration_to_ns(per)?, &mut handle) };
        check(status)?;
        Ok(Self { handle })
    }

    pub fn inspect(&mut self, cost: i32) -> Result<RateLimitDecision> {
        let mut raw = ffi::FbRateLimitResult {
            allowed: 0,
            limit: 0,
            remaining: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe { ffi::fb_fixed_window_inspect(self.handle, cost, &mut raw) })?;
        Ok(raw.into())
    }

    pub fn consume(&mut self, cost: i32) -> Result<RateLimitDecision> {
        let mut raw = ffi::FbRateLimitResult {
            allowed: 0,
            limit: 0,
            remaining: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe { ffi::fb_fixed_window_consume(self.handle, cost, &mut raw) })?;
        Ok(raw.into())
    }

    pub fn reset(&mut self) -> Result<()> {
        check(unsafe { ffi::fb_fixed_window_reset(self.handle) })
    }

    pub fn in_use(&mut self) -> Result<i32> {
        let mut in_use = 0;
        check(unsafe { ffi::fb_fixed_window_in_use(self.handle, &mut in_use) })?;
        Ok(in_use)
    }
}

impl Drop for FixedWindow {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_fixed_window_destroy(self.handle);
        }
    }
}

pub struct KeyedFixedWindow {
    handle: ffi::FbKeyedFixedWindow,
}

impl KeyedFixedWindow {
    pub fn new(limit: i32, per: Duration, max_keys: i32) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        let status = unsafe {
            ffi::fb_keyed_fixed_window_create(limit, duration_to_ns(per)?, max_keys, &mut handle)
        };
        check(status)?;
        Ok(Self { handle })
    }

    pub fn inspect(&mut self, key: &str, cost: i32) -> Result<RateLimitDecision> {
        let mut raw = ffi::FbRateLimitResult {
            allowed: 0,
            limit: 0,
            remaining: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe {
            ffi::fb_keyed_fixed_window_inspect(
                self.handle,
                key.as_ptr().cast(),
                key.len(),
                cost,
                &mut raw,
            )
        })?;
        Ok(raw.into())
    }

    pub fn consume(&mut self, key: &str, cost: i32) -> Result<RateLimitDecision> {
        let mut raw = ffi::FbRateLimitResult {
            allowed: 0,
            limit: 0,
            remaining: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe {
            ffi::fb_keyed_fixed_window_consume(
                self.handle,
                key.as_ptr().cast(),
                key.len(),
                cost,
                &mut raw,
            )
        })?;
        Ok(raw.into())
    }

    pub fn clear(&mut self, key: &str) -> Result<bool> {
        let mut cleared = 0;
        check(unsafe {
            ffi::fb_keyed_fixed_window_clear(
                self.handle,
                key.as_ptr().cast(),
                key.len(),
                &mut cleared,
            )
        })?;
        Ok(cleared != 0)
    }

    pub fn active_keys(&mut self) -> Result<i32> {
        let mut count = 0;
        check(unsafe { ffi::fb_keyed_fixed_window_active_keys(self.handle, &mut count) })?;
        Ok(count)
    }
}

impl Drop for KeyedFixedWindow {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_keyed_fixed_window_destroy(self.handle);
        }
    }
}

pub struct Bulkhead {
    handle: ffi::FbBulkhead,
}

impl Bulkhead {
    pub fn new(capacity: i32) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        check(unsafe { ffi::fb_bulkhead_create(capacity, &mut handle) })?;
        Ok(Self { handle })
    }

    pub fn inspect(&mut self) -> Result<BulkheadDecision> {
        let mut raw = ffi::FbBulkheadResult {
            allowed: 0,
            capacity: 0,
            in_use: 0,
            remaining: 0,
        };
        check(unsafe { ffi::fb_bulkhead_inspect(self.handle, &mut raw) })?;
        Ok(raw.into())
    }

    pub fn acquire(&mut self) -> Result<BulkheadDecision> {
        let mut raw = ffi::FbBulkheadResult {
            allowed: 0,
            capacity: 0,
            in_use: 0,
            remaining: 0,
        };
        check(unsafe { ffi::fb_bulkhead_acquire(self.handle, &mut raw) })?;
        Ok(raw.into())
    }

    pub fn release(&mut self) -> Result<()> {
        check(unsafe { ffi::fb_bulkhead_release(self.handle) })
    }
}

impl Drop for Bulkhead {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_bulkhead_destroy(self.handle);
        }
    }
}

pub struct BudgetLedger {
    handle: ffi::FbBudgetLedger,
}

impl BudgetLedger {
    pub fn new(limit: i64, per: Duration) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        check(unsafe { ffi::fb_budget_ledger_create(limit, duration_to_ns(per)?, &mut handle) })?;
        Ok(Self { handle })
    }

    pub fn inspect(&mut self, key: &str, cost: i64) -> Result<BudgetDecision> {
        let mut raw = ffi::FbBudgetResult {
            allowed: 0,
            limit: 0,
            used: 0,
            remaining: 0,
            cost: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe {
            ffi::fb_budget_inspect(self.handle, key.as_ptr().cast(), key.len(), cost, &mut raw)
        })?;
        Ok(raw.into())
    }

    pub fn consume(&mut self, key: &str, cost: i64) -> Result<BudgetDecision> {
        let mut raw = ffi::FbBudgetResult {
            allowed: 0,
            limit: 0,
            used: 0,
            remaining: 0,
            cost: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe {
            ffi::fb_budget_consume(self.handle, key.as_ptr().cast(), key.len(), cost, &mut raw)
        })?;
        Ok(raw.into())
    }

    pub fn refund(&mut self, key: &str, amount: i64) -> Result<BudgetDecision> {
        let mut raw = ffi::FbBudgetResult {
            allowed: 0,
            limit: 0,
            used: 0,
            remaining: 0,
            cost: 0,
            retry_after_ns: 0,
            reset_after_ns: 0,
        };
        check(unsafe {
            ffi::fb_budget_refund(
                self.handle,
                key.as_ptr().cast(),
                key.len(),
                amount,
                &mut raw,
            )
        })?;
        Ok(raw.into())
    }
}

impl Drop for BudgetLedger {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_budget_ledger_destroy(self.handle);
        }
    }
}

pub struct Timeout {
    handle: ffi::FbTimeout,
}

impl Timeout {
    pub fn new(after: Duration) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        check(unsafe { ffi::fb_timeout_create(duration_to_ns(after)?, &mut handle) })?;
        Ok(Self { handle })
    }

    pub fn expired(&mut self) -> Result<bool> {
        let mut expired = 0;
        check(unsafe { ffi::fb_timeout_expired(self.handle, &mut expired) })?;
        Ok(expired != 0)
    }

    pub fn remaining(&mut self) -> Result<Duration> {
        let mut ns = 0;
        check(unsafe { ffi::fb_timeout_remaining(self.handle, &mut ns) })?;
        Ok(ns_to_duration(ns))
    }
}

impl Drop for Timeout {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_timeout_destroy(self.handle);
        }
    }
}

pub struct Deadline {
    handle: ffi::FbDeadline,
}

impl Deadline {
    pub fn new(after: Duration) -> Result<Self> {
        init_runtime();
        let mut handle = ptr::null_mut();
        check(unsafe { ffi::fb_deadline_create(duration_to_ns(after)?, &mut handle) })?;
        Ok(Self { handle })
    }

    pub fn expired(&mut self) -> Result<bool> {
        let mut expired = 0;
        check(unsafe { ffi::fb_deadline_expired(self.handle, &mut expired) })?;
        Ok(expired != 0)
    }

    pub fn remaining(&mut self) -> Result<Duration> {
        let mut ns = 0;
        check(unsafe { ffi::fb_deadline_remaining(self.handle, &mut ns) })?;
        Ok(ns_to_duration(ns))
    }

    pub fn clamp(&mut self, requested: Duration) -> Result<Duration> {
        let mut ns = 0;
        check(unsafe { ffi::fb_deadline_clamp(self.handle, duration_to_ns(requested)?, &mut ns) })?;
        Ok(ns_to_duration(ns))
    }
}

impl Drop for Deadline {
    fn drop(&mut self) {
        unsafe {
            ffi::fb_deadline_destroy(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_formats_duration() {
        let parsed = parse_duration("1s500ms").unwrap();
        assert_eq!(parsed, Duration::from_millis(1500));
        assert_eq!(format_duration(parsed).unwrap(), "1s500ms");
    }

    #[test]
    fn token_bucket_consumes_capacity() {
        let mut bucket = TokenBucket::new(2, Duration::from_secs(1), 2).unwrap();
        assert!(bucket.consume(1).unwrap().allowed);
        assert!(bucket.consume(1).unwrap().allowed);
        assert!(!bucket.consume(1).unwrap().allowed);
    }

    #[test]
    fn fixed_window_denies_after_limit() {
        let mut limiter = FixedWindow::new(1, Duration::from_secs(1)).unwrap();
        assert!(limiter.consume(1).unwrap().allowed);
        assert!(!limiter.consume(1).unwrap().allowed);
    }

    #[test]
    fn keyed_fixed_window_isolates_keys() {
        let mut limiter = KeyedFixedWindow::new(1, Duration::from_secs(1), 8).unwrap();
        assert!(limiter.consume("a", 1).unwrap().allowed);
        assert!(!limiter.consume("a", 1).unwrap().allowed);
        assert!(limiter.consume("b", 1).unwrap().allowed);
    }

    #[test]
    fn bulkhead_tracks_capacity() {
        let mut bulkhead = Bulkhead::new(1).unwrap();
        assert!(bulkhead.acquire().unwrap().allowed);
        assert!(!bulkhead.acquire().unwrap().allowed);
        bulkhead.release().unwrap();
        assert!(bulkhead.acquire().unwrap().allowed);
    }

    #[test]
    fn budget_ledger_tracks_usage() {
        let mut budget = BudgetLedger::new(10, Duration::from_secs(60)).unwrap();
        let first = budget.consume("tenant-a", 7).unwrap();
        assert!(first.allowed);
        let second = budget.consume("tenant-a", 4).unwrap();
        assert!(!second.allowed);
    }
}
