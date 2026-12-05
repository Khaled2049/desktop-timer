// macOS blurs the screen behind the break reminder; elsewhere it only dims.
export const isMac = navigator.userAgent.includes("Mac");
// Linux uses Control + Alt so the shortcuts don't take over Control + S or P in other apps.
export const toggleShortcut = isMac ? "Control + Space" : "Control + Alt + Space";
