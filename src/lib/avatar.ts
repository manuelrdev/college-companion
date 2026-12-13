/** Profile pictures are small inline data URLs so they render offline and sync inside profile.json. */
export const AVATAR_SIZE = 192;
export const AVATAR_MAX_BYTES = 350 * 1024;
export const AVATAR_TYPES = ["image/png", "image/jpeg", "image/webp"] as const;
const PREFIX = /^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/]+=*$/;

/** The largest centered square inside a width × height image. */
export function centerSquare(width: number, height: number) {
  const side = Math.min(width, height);
  return {
    sx: Math.floor((width - side) / 2),
    sy: Math.floor((height - side) / 2),
    side,
  };
}

export function isAvatarDataUrl(value: string) {
  return value.length <= AVATAR_MAX_BYTES && PREFIX.test(value);
}

function readAsDataUrl(file: Blob) {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });
}
function loadImage(source: string) {
  return new Promise<HTMLImageElement>((resolve, reject) => {
    const image = new Image();
    image.onload = () => resolve(image);
    image.onerror = () => reject(new Error("unreadable"));
    image.src = source;
  });
}

/**
 * Center-crops and resizes a photo to 192×192 on a canvas. The file is read as a
 * data URL (not a blob: URL) so it stays within the app's image CSP.
 */
export async function avatarFromFile(file: File): Promise<string> {
  if (!(AVATAR_TYPES as readonly string[]).includes(file.type))
    throw new Error("Choose a PNG, JPEG, or WebP image.");
  if (file.size > 25 * 1024 * 1024)
    throw new Error("Choose an image smaller than 25 MB.");
  let image: HTMLImageElement;
  try {
    image = await loadImage(await readAsDataUrl(file));
  } catch {
    throw new Error("That image could not be opened. Try another photo.");
  }
  const { sx, sy, side } = centerSquare(
    image.naturalWidth || image.width,
    image.naturalHeight || image.height,
  );
  const canvas = document.createElement("canvas");
  canvas.width = AVATAR_SIZE;
  canvas.height = AVATAR_SIZE;
  const context = canvas.getContext("2d");
  if (!context || side < 1) throw new Error("That image could not be resized.");
  context.imageSmoothingQuality = "high";
  context.drawImage(image, sx, sy, side, side, 0, 0, AVATAR_SIZE, AVATAR_SIZE);
  for (const quality of [0.9, 0.8, 0.65, 0.5]) {
    const url = canvas.toDataURL("image/jpeg", quality);
    if (isAvatarDataUrl(url)) return url;
  }
  throw new Error("That image is too detailed to store. Try another photo.");
}
