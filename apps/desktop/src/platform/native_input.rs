use serde_json::Value;
use std::ffi::{CStr, CString, c_char, c_void};
unsafe extern "C" {
    fn micron_input(request: *const c_char) -> *mut c_char;
    fn free(ptr: *mut c_void);
}
pub fn perform(q: &Value) -> Result<Value, String> {
    for key in ["action", "text"] {
        if let Some(s) = q.get(key)
            && s.as_str().is_none_or(|v| v.len() > 16384)
        {
            return Err(format!("Invalid {key}"));
        }
    }
    for key in ["x", "y", "dx", "dy"] {
        if let Some(n) = q.get(key)
            && !n.as_i64().is_some_and(|v| v.abs_diff(0) <= 100000)
        {
            return Err(format!("Invalid {key}"));
        }
    }
    if q.get("modifiers").is_some_and(|v| !v.is_array()) {
        return Err("Expected modifiers list".into());
    }
    let request = CString::new(q.to_string()).map_err(|e| e.to_string())?;
    // Native code synchronously consumes the borrowed JSON and returns a strdup'd response.
    unsafe {
        let ptr = micron_input(request.as_ptr());
        if ptr.is_null() {
            return Err("Window unavailable".into());
        }
        let value = serde_json::from_slice::<Value>(CStr::from_ptr(ptr).to_bytes());
        free(ptr.cast());
        let value = value.map_err(|e| e.to_string())?;
        if let Some(msg) = value["error"].as_str() {
            return Err(msg.into());
        }
        Ok(value)
    }
}
