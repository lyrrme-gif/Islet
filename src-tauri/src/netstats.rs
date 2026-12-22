// netstats.rs: NETWORK SPEED RIGHT NOW. Windows counts the bytes every network adapter has received and sent; the page asks once a second and works out the speed from the difference.

// The adapter table and the function that frees it.
use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
// "This adapter is working".
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;

// All bytes received and sent so far by the real, connected adapters. Virtual ones (VPN, virtual machines) are left out, or the same bytes would count twice.
#[tauri::command]
pub fn net_bytes() -> Result<(u64, u64), String> {
    // Windows makes the table and hands us its address.
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    // Zero means it worked.
    if unsafe { GetIfTable2(&mut table) }.0 != 0 {
        return Err("Windows did not give the network counters.".to_string());
    }
    // The rows sit one after another, starting at "Table".
    let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
    // Add up received and sent.
    let totals = rows
        .iter()
        // Bit 1 of the flags = a real piece of hardware.
        .filter(|row| row.InterfaceAndOperStatusFlags._bitfield & 1 != 0 && row.OperStatus == IfOperStatusUp)
        .fold((0u64, 0u64), |sum, row| (sum.0 + row.InOctets, sum.1 + row.OutOctets));
    // Give the table back to Windows.
    unsafe { FreeMibTable(table as *const core::ffi::c_void) };
    Ok(totals)
}

#[cfg(test)]
mod tests {
    // The real table of this PC can be read, and something has been received since Windows started.
    #[test]
    fn reads_counters() {
        let (received, sent) = super::net_bytes().unwrap();
        println!("received {received}, sent {sent}");
        assert!(received > 0);
    }
}
