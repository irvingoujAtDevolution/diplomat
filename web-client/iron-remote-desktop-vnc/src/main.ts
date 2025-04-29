import wasm_init, {
    setup,
    DesktopSize,
    DeviceEvent,
    InputTransaction,
    SessionBuilder,
    ClipboardData,
    Extension,
} from '../../../crates/ironvnc-web/pkg/ironvnc_web';

export const init = async (log_level: string) => {
    await wasm_init();
    setup(log_level);
};

export const Backend = {
    DesktopSize: DesktopSize,
    InputTransaction: InputTransaction,
    SessionBuilder: SessionBuilder,
    ClipboardData: ClipboardData,
    DeviceEvent: DeviceEvent,
};

export const vmId = (id: string) => new Extension('vm_id', id);

export const forceFirmwareV7 = (enable: boolean) => new Extension('force_firmware_v7', enable);

export const forceWsPort = (enable: boolean) => new Extension('force_ws_port', enable);

export const enabledEncodings = (encodings: string) => new Extension('enabled_encodings', encodings);

export const disableCursor = (disable: boolean) => new Extension('disable_cursor', disable);

export const disableClipboard = (disable: boolean) => new Extension('disable_clipboard', disable);

export const disableExtendedClipboard = (disable: boolean) => new Extension('disable_extended_clipboard', disable);

export const ultraVirtualDisplay = (enable: boolean) => new Extension('ultra_virtual_display', enable);

export const resolutionQuality = (quality: string) => new Extension('resolution_quality', quality);

export const requestSharedSession = (value: boolean) => new Extension('request_shared_session', value);

export const sharingApprovalMode = (mode: string) => new Extension('sharing_approval_request', mode);

export const ardQualityMode = (mode: string) => new Extension('ard_quality_mode', mode);
