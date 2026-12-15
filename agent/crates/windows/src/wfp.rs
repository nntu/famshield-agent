#![allow(clippy::field_reassign_with_default)]

use crate::error::WindowsError;
use tracing::{info, warn};

#[cfg(windows)]
use windows::Win32::Foundation::HANDLE;
#[cfg(windows)]
use windows::Win32::NetworkManagement::WindowsFilteringPlatform::{
    FwpmEngineClose0, FwpmEngineOpen0, FwpmFilterAdd0, FwpmFilterDeleteById0,
    FWPM_CONDITION_IP_LOCAL_PORT, FWPM_CONDITION_IP_REMOTE_ADDRESS, FWPM_CONDITION_IP_REMOTE_PORT,
    FWPM_FILTER0, FWPM_FILTER_CONDITION0, FWPM_LAYER_ALE_AUTH_CONNECT_V4,
    FWPM_LAYER_ALE_AUTH_CONNECT_V6, FWPM_LAYER_OUTBOUND_TRANSPORT_V4,
    FWPM_LAYER_OUTBOUND_TRANSPORT_V6, FWPM_SESSION0, FWPM_SESSION_FLAG_DYNAMIC,
    FWPM_SUBLAYER_UNIVERSAL, FWP_ACTION_BLOCK, FWP_ACTION_PERMIT, FWP_CONDITION_VALUE0,
    FWP_MATCH_EQUAL, FWP_UINT16, FWP_UINT32, FWP_UINT8, FWP_V4_ADDR_AND_MASK, FWP_V4_ADDR_MASK,
    FWP_V6_ADDR_AND_MASK, FWP_V6_ADDR_MASK,
};

/// RAII Guard for WFP User-Mode Session (`fwpmu.dll`).
/// Uses `FWPM_SESSION_FLAG_DYNAMIC` to guarantee that Windows automatically
/// purges all registered filters if the process crashes or exits unexpectedly,
/// eliminating the risk of network lockup.
pub struct WfpSessionGuard {
    #[cfg(windows)]
    engine_handle: HANDLE,
    active: bool,
    filter_ids: Vec<u64>,
    kill_switch_filter_ids: Vec<u64>,
}

// WFP user-mode engine handles (fwpuclnt.dll) are thread-safe when synchronized.
unsafe impl Send for WfpSessionGuard {}

impl WfpSessionGuard {
    #[cfg(windows)]
    pub fn open_dynamic(session_name: &str) -> Result<Self, WindowsError> {
        let mut handle = HANDLE::default();
        let session = FWPM_SESSION0 {
            flags: FWPM_SESSION_FLAG_DYNAMIC,
            ..Default::default()
        };

        unsafe {
            let res = FwpmEngineOpen0(
                None,
                windows::Win32::System::Rpc::RPC_C_AUTHN_WINNT,
                None,
                Some(&session),
                &mut handle,
            );
            if res != 0 {
                return Err(WindowsError::Wfp(format!(
                    "FwpmEngineOpen0 failed with status code: {:#x}",
                    res
                )));
            }
        }

        info!(
            "Opened dynamic WFP user-mode session for '{}'",
            session_name
        );
        Ok(Self {
            engine_handle: handle,
            active: true,
            filter_ids: Vec::new(),
            kill_switch_filter_ids: Vec::new(),
        })
    }

    #[cfg(not(windows))]
    pub fn open_dynamic(session_name: &str) -> Result<Self, WindowsError> {
        info!(
            "Mock dynamic WFP session for '{}' on non-windows platform",
            session_name
        );
        Ok(Self {
            active: true,
            filter_ids: Vec::new(),
            kill_switch_filter_ids: Vec::new(),
        })
    }

    /// Block all external outbound Port 53 (DNS) traffic, forcing local resolution through
    /// FamShield's loopback DNS filter while permitting explicitly configured upstream IPs.
    #[cfg(windows)]
    pub fn block_external_dns(
        &mut self,
        permitted_upstream_ips: &[std::net::Ipv4Addr],
    ) -> Result<Vec<u64>, WindowsError> {
        let mut added = Vec::new();

        // 1. Permit Loopback DNS (127.0.0.0/8 : 53) with higher priority (Weight 15)
        let permit_loopback_id = self.add_permit_loopback_dns_v4()?;
        added.push(permit_loopback_id);

        // 2. Permit configured upstream DNS servers with higher priority (Weight 15)
        for &upstream_ip in permitted_upstream_ips {
            let permit_upstream_id = self.add_permit_ip_dns_v4(upstream_ip)?;
            added.push(permit_upstream_id);
        }

        // 3. Block all remaining outbound IPv4 Port 53 (Weight 10)
        let block_v4_id = self.add_block_dns_v4()?;
        added.push(block_v4_id);

        // 4. Block all outbound IPv6 Port 53 (Weight 10)
        let block_v6_id = self.add_block_dns_v6()?;
        added.push(block_v6_id);

        self.filter_ids.extend(&added);
        info!(
            "Successfully installed {} WFP DNS enforcement filters",
            added.len()
        );
        Ok(added)
    }

    #[cfg(not(windows))]
    pub fn block_external_dns(
        &mut self,
        _permitted_upstream_ips: &[std::net::Ipv4Addr],
    ) -> Result<Vec<u64>, WindowsError> {
        let mock_ids = vec![101, 102, 103, 104];
        self.filter_ids.extend(&mock_ids);
        info!("Mock registered 4 WFP Port 53 enforcement filters");
        Ok(mock_ids)
    }

    #[cfg(windows)]
    fn add_permit_loopback_dns_v4(&self) -> Result<u64, WindowsError> {
        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = 53;

        let mut mask = FWP_V4_ADDR_AND_MASK::default();
        mask.addr = 0x7f000000;
        mask.mask = 0xff000000;
        let mut addr_val = FWP_CONDITION_VALUE0::default();
        addr_val.r#type = FWP_V4_ADDR_MASK;
        addr_val.Anonymous.v4AddrMask = &mut mask;

        let mut conditions = [
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: port_val,
            },
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: addr_val,
            },
        ];

        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(
            windows::core::w!("FamShield-Permit-Loopback-DNS").as_ptr() as *mut u16,
        );
        filter.layerKey = FWPM_LAYER_ALE_AUTH_CONNECT_V4;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = 15;
        filter.action.r#type = FWP_ACTION_PERMIT;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 (permit loopback) failed with code: {:#x}",
                res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_permit_ip_dns_v4(&self, ip: std::net::Ipv4Addr) -> Result<u64, WindowsError> {
        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = 53;

        let mut addr_val = FWP_CONDITION_VALUE0::default();
        addr_val.r#type = FWP_UINT32;
        addr_val.Anonymous.uint32 = u32::from_be_bytes(ip.octets());

        let mut conditions = [
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: port_val,
            },
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: addr_val,
            },
        ];

        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(
            windows::core::w!("FamShield-Permit-Upstream-DNS").as_ptr() as *mut u16,
        );
        filter.layerKey = FWPM_LAYER_ALE_AUTH_CONNECT_V4;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        // Weight 12: higher than external DNS block (10), lower than kill-switch block (14).
        filter.weight.Anonymous.uint8 = 12;
        filter.action.r#type = FWP_ACTION_PERMIT;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 (permit upstream {}) failed with code: {:#x}",
                ip, res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_block_dns_v4(&self) -> Result<u64, WindowsError> {
        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = 53;

        let mut conditions = [FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: port_val,
        }];

        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(
            windows::core::w!("FamShield-Block-External-DNS-IPv4").as_ptr() as *mut u16,
        );
        filter.layerKey = FWPM_LAYER_ALE_AUTH_CONNECT_V4;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = 10;
        filter.action.r#type = FWP_ACTION_BLOCK;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 (block v4 dns) failed with code: {:#x}",
                res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_block_dns_v6(&self) -> Result<u64, WindowsError> {
        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = 53;

        let mut conditions = [FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: port_val,
        }];

        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(
            windows::core::w!("FamShield-Block-External-DNS-IPv6").as_ptr() as *mut u16,
        );
        filter.layerKey = FWPM_LAYER_ALE_AUTH_CONNECT_V6;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = 10;
        filter.action.r#type = FWP_ACTION_BLOCK;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 (block v6 dns) failed with code: {:#x}",
                res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_block_port_v4(&self, port: u16, name: &str) -> Result<u64, WindowsError> {
        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = port;

        let mut conditions = [FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: port_val,
        }];

        let mut wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(wide_name.as_mut_ptr());
        filter.layerKey = FWPM_LAYER_ALE_AUTH_CONNECT_V4;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = 10;
        filter.action.r#type = FWP_ACTION_BLOCK;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 (block v4 port {}) failed with code: {:#x}",
                port, res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_block_port_v6(&self, port: u16, name: &str) -> Result<u64, WindowsError> {
        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = port;

        let mut conditions = [FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_PORT,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: port_val,
        }];

        let mut wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(wide_name.as_mut_ptr());
        filter.layerKey = FWPM_LAYER_ALE_AUTH_CONNECT_V6;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = 10;
        filter.action.r#type = FWP_ACTION_BLOCK;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 (block v6 port {}) failed with code: {:#x}",
                port, res
            )));
        }
        Ok(filter_id)
    }

    /// Block common VPN and encrypted DNS bypass ports (DoT 853, OpenVPN 1194, WireGuard 51820)
    /// on both IPv4 and IPv6 using the active dynamic WFP session.
    #[cfg(windows)]
    pub fn block_bypass_vpn_ports(&mut self) -> Result<Vec<u64>, WindowsError> {
        let added = vec![
            // 1. Port 853: DNS-over-TLS (DoT)
            self.add_block_port_v4(853, "FamShield-Block-DoT-Port853-IPv4")?,
            self.add_block_port_v6(853, "FamShield-Block-DoT-Port853-IPv6")?,
            // 2. Port 1194: OpenVPN
            self.add_block_port_v4(1194, "FamShield-Block-OpenVPN-Port1194-IPv4")?,
            self.add_block_port_v6(1194, "FamShield-Block-OpenVPN-Port1194-IPv6")?,
            // 3. Port 51820: WireGuard
            self.add_block_port_v4(51820, "FamShield-Block-WireGuard-Port51820-IPv4")?,
            self.add_block_port_v6(51820, "FamShield-Block-WireGuard-Port51820-IPv6")?,
        ];

        self.filter_ids.extend(&added);
        info!(
            "Successfully installed {} WFP anti-bypass port filters (DoT 853, OpenVPN 1194, WireGuard 51820)",
            added.len()
        );
        Ok(added)
    }

    #[cfg(not(windows))]
    pub fn block_bypass_vpn_ports(&mut self) -> Result<Vec<u64>, WindowsError> {
        let mock_ids = vec![201, 202, 203, 204, 205, 206];
        self.filter_ids.extend(&mock_ids);
        info!("Mock registered 6 WFP anti-bypass port filters");
        Ok(mock_ids)
    }

    #[cfg(windows)]
    fn add_permit_conditions(
        &self,
        layer: windows::core::GUID,
        conditions: &mut [FWPM_FILTER_CONDITION0],
        weight: u8,
        name: &str,
    ) -> Result<u64, WindowsError> {
        let mut wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(wide_name.as_mut_ptr());
        filter.layerKey = layer;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = weight;
        filter.action.r#type = FWP_ACTION_PERMIT;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 ({}) failed with code: {:#x}",
                name, res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_permit_v4_subnet(
        &self,
        layer: windows::core::GUID,
        addr: u32,
        mask_val: u32,
        weight: u8,
        name: &str,
    ) -> Result<u64, WindowsError> {
        let mut mask = FWP_V4_ADDR_AND_MASK {
            addr,
            mask: mask_val,
        };
        let mut addr_val = FWP_CONDITION_VALUE0::default();
        addr_val.r#type = FWP_V4_ADDR_MASK;
        addr_val.Anonymous.v4AddrMask = &mut mask;

        let mut conditions = [FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: addr_val,
        }];

        self.add_permit_conditions(layer, &mut conditions, weight, name)
    }

    #[cfg(windows)]
    fn add_permit_v4_subnet_local_port(
        &self,
        layer: windows::core::GUID,
        addr: u32,
        mask_val: u32,
        local_port: u16,
        weight: u8,
        name: &str,
    ) -> Result<u64, WindowsError> {
        let mut mask = FWP_V4_ADDR_AND_MASK {
            addr,
            mask: mask_val,
        };
        let mut addr_val = FWP_CONDITION_VALUE0::default();
        addr_val.r#type = FWP_V4_ADDR_MASK;
        addr_val.Anonymous.v4AddrMask = &mut mask;

        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = local_port;

        let mut conditions = [
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: addr_val,
            },
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_LOCAL_PORT,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: port_val,
            },
        ];

        self.add_permit_conditions(layer, &mut conditions, weight, name)
    }

    #[cfg(windows)]
    fn add_permit_v6_subnet_local_port(
        &self,
        layer: windows::core::GUID,
        addr: [u8; 16],
        prefix_length: u8,
        local_port: u16,
        weight: u8,
        name: &str,
    ) -> Result<u64, WindowsError> {
        let mut mask = FWP_V6_ADDR_AND_MASK {
            addr,
            prefixLength: prefix_length,
        };
        let mut addr_val = FWP_CONDITION_VALUE0::default();
        addr_val.r#type = FWP_V6_ADDR_MASK;
        addr_val.Anonymous.v6AddrMask = &mut mask;

        let mut port_val = FWP_CONDITION_VALUE0::default();
        port_val.r#type = FWP_UINT16;
        port_val.Anonymous.uint16 = local_port;

        let mut conditions = [
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: addr_val,
            },
            FWPM_FILTER_CONDITION0 {
                fieldKey: FWPM_CONDITION_IP_LOCAL_PORT,
                matchType: FWP_MATCH_EQUAL,
                conditionValue: port_val,
            },
        ];

        self.add_permit_conditions(layer, &mut conditions, weight, name)
    }

    #[cfg(windows)]
    fn add_permit_v6_subnet(
        &self,
        layer: windows::core::GUID,
        addr: [u8; 16],
        prefix_length: u8,
        weight: u8,
        name: &str,
    ) -> Result<u64, WindowsError> {
        let mut mask = FWP_V6_ADDR_AND_MASK {
            addr,
            prefixLength: prefix_length,
        };
        let mut addr_val = FWP_CONDITION_VALUE0::default();
        addr_val.r#type = FWP_V6_ADDR_MASK;
        addr_val.Anonymous.v6AddrMask = &mut mask;

        let mut conditions = [FWPM_FILTER_CONDITION0 {
            fieldKey: FWPM_CONDITION_IP_REMOTE_ADDRESS,
            matchType: FWP_MATCH_EQUAL,
            conditionValue: addr_val,
        }];

        let mut wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(wide_name.as_mut_ptr());
        filter.layerKey = layer;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = weight;
        filter.action.r#type = FWP_ACTION_PERMIT;
        filter.numFilterConditions = conditions.len() as u32;
        filter.filterCondition = conditions.as_mut_ptr();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 ({}) failed with code: {:#x}",
                name, res
            )));
        }
        Ok(filter_id)
    }

    #[cfg(windows)]
    fn add_block_all_layer(
        &self,
        layer: windows::core::GUID,
        weight: u8,
        name: &str,
    ) -> Result<u64, WindowsError> {
        let mut wide_name: Vec<u16> = name.encode_utf16().chain(std::iter::once(0)).collect();
        let mut filter = FWPM_FILTER0::default();
        filter.displayData.name = windows::core::PWSTR(wide_name.as_mut_ptr());
        filter.layerKey = layer;
        filter.subLayerKey = FWPM_SUBLAYER_UNIVERSAL;
        filter.weight.r#type = FWP_UINT8;
        filter.weight.Anonymous.uint8 = weight;
        filter.action.r#type = FWP_ACTION_BLOCK;
        filter.numFilterConditions = 0;
        filter.filterCondition = std::ptr::null_mut();

        let mut filter_id = 0u64;
        let res =
            unsafe { FwpmFilterAdd0(self.engine_handle, &filter, None, Some(&mut filter_id)) };
        if res != 0 {
            return Err(WindowsError::Wfp(format!(
                "FwpmFilterAdd0 ({}) failed with code: {:#x}",
                name, res
            )));
        }
        Ok(filter_id)
    }

    /// Enable the internet kill-switch on both ALE_AUTH_CONNECT and OUTBOUND_TRANSPORT layers
    /// (cutting established TCP/UDP/QUIC flows immediately) while permitting loopback,
    /// optional private LAN subnets, and optional Cloud Server / NATS bypass IPs at Weight 15.
    #[cfg(windows)]
    pub fn enable_internet_kill_switch(
        &mut self,
        allow_lan: bool,
        bypass_ips: &[std::net::IpAddr],
        admin_lan_port: Option<u16>,
    ) -> Result<(), WindowsError> {
        if !self.kill_switch_filter_ids.is_empty() {
            return Ok(());
        }

        let mut added = Vec::new();
        let v4_layers = [
            (FWPM_LAYER_ALE_AUTH_CONNECT_V4, "ALE"),
            (FWPM_LAYER_OUTBOUND_TRANSPORT_V4, "Transport"),
        ];
        let v6_layers = [
            (FWPM_LAYER_ALE_AUTH_CONNECT_V6, "ALE"),
            (FWPM_LAYER_OUTBOUND_TRANSPORT_V6, "Transport"),
        ];

        let mut loopback_v6 = [0u8; 16];
        loopback_v6[15] = 1;
        let mut link_local_v6 = [0u8; 16];
        link_local_v6[0] = 0xfe;
        link_local_v6[1] = 0x80;
        let mut ula_v6 = [0u8; 16];
        ula_v6[0] = 0xfc;

        for (layer, tag) in v4_layers {
            added.push(self.add_permit_v4_subnet(
                layer,
                0x7f000000,
                0xff000000,
                15,
                &format!("FamShield-KS-Loopback-V4-{}", tag),
            )?);

            if allow_lan {
                let lan_subnets = [
                    (0x0a000000u32, 0xff000000u32, "LAN10"),
                    (0xac100000u32, 0xfff00000u32, "LAN172"),
                    (0xc0a80000u32, 0xffff0000u32, "LAN192"),
                    (0xa9fe0000u32, 0xffff0000u32, "LinkLocal"),
                    (0xffffffffu32, 0xffffffffu32, "Broadcast"),
                ];
                for (addr, mask, label) in lan_subnets {
                    added.push(self.add_permit_v4_subnet(
                        layer,
                        addr,
                        mask,
                        15,
                        &format!("FamShield-KS-{}-{}", label, tag),
                    )?);
                }
            } else if tag == "Transport" {
                if let Some(port) = admin_lan_port {
                    let lan_subnets = [
                        (0x0a000000u32, 0xff000000u32, "AdminLAN10"),
                        (0xac100000u32, 0xfff00000u32, "AdminLAN172"),
                        (0xc0a80000u32, 0xffff0000u32, "AdminLAN192"),
                        (0xa9fe0000u32, 0xffff0000u32, "AdminLinkLocal"),
                    ];
                    for (addr, mask, label) in lan_subnets {
                        added.push(self.add_permit_v4_subnet_local_port(
                            layer,
                            addr,
                            mask,
                            port,
                            15,
                            &format!("FamShield-KS-{}-{}", label, tag),
                        )?);
                    }
                }
            }

            for (idx, ip) in bypass_ips.iter().enumerate() {
                if let std::net::IpAddr::V4(v4) = ip {
                    added.push(self.add_permit_v4_subnet(
                        layer,
                        u32::from_be_bytes(v4.octets()),
                        0xffffffff,
                        15,
                        &format!("FamShield-KS-BypassV4-{}-{}", idx, tag),
                    )?);
                }
            }

            added.push(self.add_block_all_layer(
                layer,
                14,
                &format!("FamShield-KS-BlockAll-V4-{}", tag),
            )?);
        }

        for (layer, tag) in v6_layers {
            added.push(self.add_permit_v6_subnet(
                layer,
                loopback_v6,
                128,
                15,
                &format!("FamShield-KS-Loopback-V6-{}", tag),
            )?);

            if allow_lan {
                added.push(self.add_permit_v6_subnet(
                    layer,
                    link_local_v6,
                    10,
                    15,
                    &format!("FamShield-KS-LinkLocalV6-{}", tag),
                )?);
                added.push(self.add_permit_v6_subnet(
                    layer,
                    ula_v6,
                    7,
                    15,
                    &format!("FamShield-KS-ULAV6-{}", tag),
                )?);
            } else if tag == "Transport" {
                if let Some(port) = admin_lan_port {
                    added.push(self.add_permit_v6_subnet_local_port(
                        layer,
                        link_local_v6,
                        10,
                        port,
                        15,
                        &format!("FamShield-KS-AdminLinkLocalV6-{}", tag),
                    )?);
                    added.push(self.add_permit_v6_subnet_local_port(
                        layer,
                        ula_v6,
                        7,
                        port,
                        15,
                        &format!("FamShield-KS-AdminULAV6-{}", tag),
                    )?);
                }
            }

            for (idx, ip) in bypass_ips.iter().enumerate() {
                if let std::net::IpAddr::V6(v6) = ip {
                    added.push(self.add_permit_v6_subnet(
                        layer,
                        v6.octets(),
                        128,
                        15,
                        &format!("FamShield-KS-BypassV6-{}-{}", idx, tag),
                    )?);
                }
            }

            added.push(self.add_block_all_layer(
                layer,
                14,
                &format!("FamShield-KS-BlockAll-V6-{}", tag),
            )?);
        }

        self.kill_switch_filter_ids.extend(added);
        info!(
            "WFP Internet Kill-Switch ARMED ({} filters, allow_lan={}, bypass_ips={})",
            self.kill_switch_filter_ids.len(),
            allow_lan,
            bypass_ips.len()
        );
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn enable_internet_kill_switch(
        &mut self,
        _allow_lan: bool,
        _bypass_ips: &[std::net::IpAddr],
        _admin_lan_port: Option<u16>,
    ) -> Result<(), WindowsError> {
        if !self.kill_switch_filter_ids.is_empty() {
            return Ok(());
        }
        self.kill_switch_filter_ids.extend([301, 302, 303, 304]);
        info!("Mock WFP Internet Kill-Switch ARMED");
        Ok(())
    }

    /// Disable the internet kill-switch, restoring normal outbound network connectivity.
    pub fn disable_internet_kill_switch(&mut self) -> Result<(), WindowsError> {
        if self.kill_switch_filter_ids.is_empty() {
            return Ok(());
        }
        let ids = std::mem::take(&mut self.kill_switch_filter_ids);
        for id in ids {
            if let Err(e) = self.remove_filter(id) {
                warn!("Failed to remove WFP kill-switch filter {}: {}", id, e);
            }
        }
        info!("WFP Internet Kill-Switch DISARMED (network connectivity restored)");
        Ok(())
    }

    pub fn is_internet_kill_switch_active(&self) -> bool {
        !self.kill_switch_filter_ids.is_empty()
    }

    /// Remove a specific filter by its ID.
    #[cfg(windows)]
    pub fn remove_filter(&mut self, filter_id: u64) -> Result<(), WindowsError> {
        if self.active && !self.engine_handle.is_invalid() {
            let res = unsafe { FwpmFilterDeleteById0(self.engine_handle, filter_id) };
            if res != 0 {
                return Err(WindowsError::Wfp(format!(
                    "FwpmFilterDeleteById0 failed for filter {}: {:#x}",
                    filter_id, res
                )));
            }
            self.filter_ids.retain(|&id| id != filter_id);
            info!("Removed WFP filter {}", filter_id);
        }
        Ok(())
    }

    #[cfg(not(windows))]
    pub fn remove_filter(&mut self, filter_id: u64) -> Result<(), WindowsError> {
        self.filter_ids.retain(|&id| id != filter_id);
        info!("Mock removed WFP filter {}", filter_id);
        Ok(())
    }

    /// Remove all registered filters from this session.
    pub fn remove_all_filters(&mut self) -> Result<(), WindowsError> {
        let _ = self.disable_internet_kill_switch();
        let ids = self.filter_ids.clone();
        for id in ids {
            if let Err(e) = self.remove_filter(id) {
                warn!("Failed to remove WFP filter {}: {}", id, e);
            }
        }
        self.filter_ids.clear();
        Ok(())
    }

    pub fn filter_count(&self) -> usize {
        self.filter_ids.len() + self.kill_switch_filter_ids.len()
    }

    pub fn is_active(&self) -> bool {
        self.active
    }
}

impl Drop for WfpSessionGuard {
    fn drop(&mut self) {
        #[cfg(windows)]
        if self.active && !self.engine_handle.is_invalid() {
            let _ = self.remove_all_filters();
            unsafe {
                let _ = FwpmEngineClose0(self.engine_handle);
            }
            info!("Released WFP user-mode session handle cleanly");
            self.active = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wfp_session_lifecycle() {
        // Dynamic session creation should either succeed or fail gracefully without panicking
        match WfpSessionGuard::open_dynamic("FamShieldTestSession") {
            Ok(mut guard) => {
                assert!(guard.is_active());
                assert_eq!(guard.filter_count(), 0);

                // Attempting filter addition - requires admin rights on Windows
                let _ = guard.block_external_dns(&[]);
                let _ = guard.block_bypass_vpn_ports();
                let _ = guard.remove_all_filters();
            }
            Err(e) => {
                // If unprivileged on Windows, FwpmEngineOpen0 or permissions return an error cleanly
                tracing::warn!("WFP session test skipped due to environment: {}", e);
            }
        }
    }
}
