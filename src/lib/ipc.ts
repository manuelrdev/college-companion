import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  bootstrapSchema,
  rootSelectionSchema,
  folderSelectionSchema,
  type ProfileInput,
  type ClassInput,
} from "./contracts";

export const nativeAvailable = isTauri();
export const api = {
  bootstrap: async () => bootstrapSchema.parse(await invoke("get_bootstrap")),
  chooseRoot: async () =>
    rootSelectionSchema.nullable().parse(await invoke("choose_storage_root")),
  finishOnboarding: async (rootHandle: string, input: ProfileInput) =>
    bootstrapSchema.parse(
      await invoke("finish_onboarding", { rootHandle, input }),
    ),
  openLibrary: async (rootHandle: string) =>
    bootstrapSchema.parse(await invoke("open_library", { rootHandle })),
  createClass: async (input: ClassInput, parentHandle: string | null = null) =>
    bootstrapSchema.parse(
      await invoke("create_class", { input, parentHandle }),
    ),
  chooseClassParent: async () =>
    folderSelectionSchema.nullable().parse(await invoke("choose_class_parent")),
  openClass: async () =>
    bootstrapSchema.nullable().parse(await invoke("open_class_folder")),
  selectClass: async (id: string) =>
    bootstrapSchema.parse(await invoke("select_class", { id })),
  updateProfile: async (input: ProfileInput, expectedRevision: string) =>
    bootstrapSchema.parse(
      await invoke("update_profile", { input, expectedRevision }),
    ),
  revealFolder: async (classId: string | null = null) => {
    await invoke("reveal_folder", { classId });
  },
};

export function errorMessage(error: unknown): string {
  if (
    error &&
    typeof error === "object" &&
    "message" in error &&
    typeof error.message === "string"
  )
    return error.message;
  if (typeof error === "string") return error;
  return "Something could not finish. Your saved files are preserved. Please try again.";
}
