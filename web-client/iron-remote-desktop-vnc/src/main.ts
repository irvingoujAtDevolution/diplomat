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

export const pixelFormat = (format: string) => new Extension('pixel_format', format);

export const enableCursor = (enable: boolean) => new Extension('enable_cursor', enable);

export const enableExtendedClipboard = (enable: boolean) => new Extension('enable_extended_clipboard', enable);

export const jpegQualityLevel = (level: number) => new Extension('jpeg_quality_level', level);

export const ultraVirtualDisplay = (enable: boolean) => new Extension('ultra_virtual_display', enable);

export const resolutionQuality = (quality: string) => new Extension('resolution_quality', quality);

export const requestSharedSession = (value: boolean) => new Extension('request_shared_session', value);

export const sharingApprovalMode = (mode: string) => new Extension('sharing_approval_mode', mode);

export const ardQualityMode = (mode: string) => new Extension('ard_quality_mode', mode);

export const ardSessionTarget = (target: 'console' | 'virtual-display') =>
    new Extension('ard_session_target', target);

export const ardSessionVisibility = (show: boolean, text: string) =>
    show ? new Extension('ard_show_session', true) : new Extension('ard_hide_session', text);

export const lockArdScreen = (text: string) => new Extension('ard_lock_screen', text);

export const unlockArdScreen = () => new Extension('ard_unlock_screen', true);

export const preconnectionBlob = (blob: string, id = 0) => new Extension('preconnection_blob', [blob, id]);

export const wheelSpeedFactor = (factor: number) => new Extension('wheel_speed_factor', factor);

export const dynamicResizingSupportedCallback = (callback: DynamicResizingSupportedCallback) =>
    new Extension('dynamic_resizing_supported_callback', callback);

interface DynamicResizingSupportedCallback {
    (): void;
}
