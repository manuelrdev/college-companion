export const isWindows = /Windows/i.test(navigator.userAgent);
export const platformName = isWindows ? "Windows" : "macOS";
