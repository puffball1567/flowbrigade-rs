use std::ffi::{c_char, c_double, c_int, c_void};

pub const FB_OK: c_int = 0;
pub const FB_ERR_INVALID_ARGUMENT: c_int = 1;
pub const FB_ERR_BUFFER_TOO_SMALL: c_int = 2;
pub const FB_ERR_INTERNAL: c_int = 100;

pub const FB_NO_JITTER: c_int = 0;
pub const FB_FULL_JITTER: c_int = 1;
pub const FB_EQUAL_JITTER: c_int = 2;
pub const FB_DECORRELATED_JITTER: c_int = 3;

pub type FbBackoffPolicy = *mut c_void;
pub type FbTokenBucket = *mut c_void;
pub type FbFixedWindow = *mut c_void;
pub type FbKeyedFixedWindow = *mut c_void;
pub type FbBulkhead = *mut c_void;
pub type FbTimeout = *mut c_void;
pub type FbDeadline = *mut c_void;
pub type FbBudgetLedger = *mut c_void;

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FbRateLimitResult {
    pub allowed: c_int,
    pub limit: c_int,
    pub remaining: c_int,
    pub retry_after_ns: i64,
    pub reset_after_ns: i64,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FbBulkheadResult {
    pub allowed: c_int,
    pub capacity: c_int,
    pub in_use: c_int,
    pub remaining: c_int,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FbBudgetResult {
    pub allowed: c_int,
    pub limit: i64,
    pub used: i64,
    pub remaining: i64,
    pub cost: i64,
    pub retry_after_ns: i64,
    pub reset_after_ns: i64,
}

extern "C" {
    pub fn NimMain();

    pub fn fb_abi_version() -> c_int;
    pub fn fb_abi_version_string() -> *const c_char;
    pub fn fb_abi_supports(
        feature: *const c_char,
        feature_len: usize,
        out_supported: *mut c_int,
    ) -> c_int;
    pub fn fb_last_error() -> *const c_char;

    pub fn fb_duration_parse(input: *const c_char, input_len: usize, out_ns: *mut i64) -> c_int;
    pub fn fb_duration_format(
        duration_ns: i64,
        buffer: *mut c_char,
        buffer_len: usize,
        out_len: *mut usize,
    ) -> c_int;

    pub fn fb_fixed_backoff_create(
        delay_ns: i64,
        jitter: c_int,
        out_handle: *mut FbBackoffPolicy,
    ) -> c_int;
    pub fn fb_linear_backoff_create(
        initial_ns: i64,
        increment_ns: i64,
        max_delay_ns: i64,
        jitter: c_int,
        out_handle: *mut FbBackoffPolicy,
    ) -> c_int;
    pub fn fb_exp_backoff_create(
        initial_ns: i64,
        factor: c_double,
        max_delay_ns: i64,
        jitter: c_int,
        out_handle: *mut FbBackoffPolicy,
    ) -> c_int;
    pub fn fb_backoff_destroy(handle: FbBackoffPolicy);
    pub fn fb_backoff_delay_for(
        handle: FbBackoffPolicy,
        attempt: c_int,
        out_delay_ns: *mut i64,
    ) -> c_int;

    pub fn fb_token_bucket_create(
        rate: c_int,
        per_ns: i64,
        burst: c_int,
        out_handle: *mut FbTokenBucket,
    ) -> c_int;
    pub fn fb_token_bucket_destroy(handle: FbTokenBucket);
    pub fn fb_token_bucket_inspect(
        handle: FbTokenBucket,
        cost: c_int,
        out_result: *mut FbRateLimitResult,
    ) -> c_int;
    pub fn fb_token_bucket_consume(
        handle: FbTokenBucket,
        cost: c_int,
        out_result: *mut FbRateLimitResult,
    ) -> c_int;
    pub fn fb_token_bucket_reset(handle: FbTokenBucket) -> c_int;
    pub fn fb_token_bucket_available_tokens(handle: FbTokenBucket, out_tokens: *mut c_int)
        -> c_int;

    pub fn fb_fixed_window_create(
        limit: c_int,
        per_ns: i64,
        out_handle: *mut FbFixedWindow,
    ) -> c_int;
    pub fn fb_fixed_window_destroy(handle: FbFixedWindow);
    pub fn fb_fixed_window_inspect(
        handle: FbFixedWindow,
        cost: c_int,
        out_result: *mut FbRateLimitResult,
    ) -> c_int;
    pub fn fb_fixed_window_consume(
        handle: FbFixedWindow,
        cost: c_int,
        out_result: *mut FbRateLimitResult,
    ) -> c_int;
    pub fn fb_fixed_window_reset(handle: FbFixedWindow) -> c_int;
    pub fn fb_fixed_window_in_use(handle: FbFixedWindow, out_in_use: *mut c_int) -> c_int;

    pub fn fb_keyed_fixed_window_create(
        limit: c_int,
        per_ns: i64,
        max_keys: c_int,
        out_handle: *mut FbKeyedFixedWindow,
    ) -> c_int;
    pub fn fb_keyed_fixed_window_destroy(handle: FbKeyedFixedWindow);
    pub fn fb_keyed_fixed_window_inspect(
        handle: FbKeyedFixedWindow,
        key: *const c_char,
        key_len: usize,
        cost: c_int,
        out_result: *mut FbRateLimitResult,
    ) -> c_int;
    pub fn fb_keyed_fixed_window_consume(
        handle: FbKeyedFixedWindow,
        key: *const c_char,
        key_len: usize,
        cost: c_int,
        out_result: *mut FbRateLimitResult,
    ) -> c_int;
    pub fn fb_keyed_fixed_window_clear(
        handle: FbKeyedFixedWindow,
        key: *const c_char,
        key_len: usize,
        out_cleared: *mut c_int,
    ) -> c_int;
    pub fn fb_keyed_fixed_window_active_keys(
        handle: FbKeyedFixedWindow,
        out_count: *mut c_int,
    ) -> c_int;

    pub fn fb_bulkhead_create(capacity: c_int, out_handle: *mut FbBulkhead) -> c_int;
    pub fn fb_bulkhead_destroy(handle: FbBulkhead);
    pub fn fb_bulkhead_inspect(handle: FbBulkhead, out_result: *mut FbBulkheadResult) -> c_int;
    pub fn fb_bulkhead_acquire(handle: FbBulkhead, out_result: *mut FbBulkheadResult) -> c_int;
    pub fn fb_bulkhead_release(handle: FbBulkhead) -> c_int;

    pub fn fb_budget_ledger_create(
        limit: i64,
        per_ns: i64,
        out_handle: *mut FbBudgetLedger,
    ) -> c_int;
    pub fn fb_budget_ledger_destroy(handle: FbBudgetLedger);
    pub fn fb_budget_inspect(
        handle: FbBudgetLedger,
        key: *const c_char,
        key_len: usize,
        cost: i64,
        out_result: *mut FbBudgetResult,
    ) -> c_int;
    pub fn fb_budget_consume(
        handle: FbBudgetLedger,
        key: *const c_char,
        key_len: usize,
        cost: i64,
        out_result: *mut FbBudgetResult,
    ) -> c_int;
    pub fn fb_budget_refund(
        handle: FbBudgetLedger,
        key: *const c_char,
        key_len: usize,
        amount: i64,
        out_result: *mut FbBudgetResult,
    ) -> c_int;

    pub fn fb_timeout_create(after_ns: i64, out_handle: *mut FbTimeout) -> c_int;
    pub fn fb_timeout_destroy(handle: FbTimeout);
    pub fn fb_timeout_expired(handle: FbTimeout, out_expired: *mut c_int) -> c_int;
    pub fn fb_timeout_remaining(handle: FbTimeout, out_remaining_ns: *mut i64) -> c_int;

    pub fn fb_deadline_create(after_ns: i64, out_handle: *mut FbDeadline) -> c_int;
    pub fn fb_deadline_destroy(handle: FbDeadline);
    pub fn fb_deadline_expired(handle: FbDeadline, out_expired: *mut c_int) -> c_int;
    pub fn fb_deadline_remaining(handle: FbDeadline, out_remaining_ns: *mut i64) -> c_int;
    pub fn fb_deadline_clamp(
        handle: FbDeadline,
        requested_ns: i64,
        out_clamped_ns: *mut i64,
    ) -> c_int;
}
