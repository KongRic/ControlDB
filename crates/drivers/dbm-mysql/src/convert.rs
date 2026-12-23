use dbm_core::CellValue;
use mysql_async::Value;

/// Convert a raw `mysql_async::Value` into a driver-agnostic `CellValue`.
pub fn mysql_value_to_cell(value: &Value) -> CellValue {
    match value {
        Value::NULL => CellValue::Null,
        Value::Bytes(bytes) => match std::str::from_utf8(bytes) {
            Ok(s) => CellValue::Text(s.to_string()),
            Err(_) => CellValue::Bytes(bytes.clone()),
        },
        Value::Int(v) => CellValue::Int(*v),
        Value::UInt(v) => CellValue::UInt(*v),
        Value::Float(v) => CellValue::Float(f64::from(*v)),
        Value::Double(v) => CellValue::Float(*v),
        Value::Date(year, month, day, hour, minute, second, micros) => {
            if *hour == 0 && *minute == 0 && *second == 0 && *micros == 0 {
                CellValue::DateTime(format!("{year:04}-{month:02}-{day:02}"))
            } else if *micros == 0 {
                CellValue::DateTime(format!(
                    "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"
                ))
            } else {
                CellValue::DateTime(format!(
                    "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}.{micros:06}"
                ))
            }
        }
        Value::Time(is_neg, days, hours, minutes, seconds, micros) => {
            let sign = if *is_neg { "-" } else { "" };
            let total_hours = u64::from(*days) * 24 + u64::from(*hours);
            if *micros == 0 {
                CellValue::DateTime(format!("{sign}{total_hours:02}:{minutes:02}:{seconds:02}"))
            } else {
                CellValue::DateTime(format!(
                    "{sign}{total_hours:02}:{minutes:02}:{seconds:02}.{micros:06}"
                ))
            }
        }
    }
}
