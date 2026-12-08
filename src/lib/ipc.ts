import { invoke, isTauri } from "@tauri-apps/api/core";
import {
  bootstrapSchema,
  rootSelectionSchema,
  folderSelectionSchema,
  type ProfileInput,
  type ClassInput,
  type SemesterInput,
  type SearchScope,
  migrationPreviewSchema,
  searchHitSchema,
  semesterSchema,
} from "./contracts";

export const nativeAvailable = isTauri();
export const api = {
  bootstrap: async () => bootstrapSchema.parse(await invoke("get_bootstrap")),
  migrationPreview: async (
    input: SemesterInput,
    restart = false,
    destinationHandle: string | null = null,
  ) =>
    migrationPreviewSchema.parse(
      await invoke("library_migration_preview", {
        input,
        restart,
        destinationHandle,
      }),
    ),
  migrate: async (token: string) =>
    bootstrapSchema.parse(await invoke("library_migrate", { token })),
  semesters: async () =>
    semesterSchema.array().parse(await invoke("semester_list")),
  createSemester: async (input: SemesterInput) =>
    bootstrapSchema.parse(await invoke("semester_create", { input })),
  selectSemester: async (id: string) =>
    bootstrapSchema.parse(await invoke("semester_select", { id })),
  selectWorkspace: async (semesterId: string | null) =>
    bootstrapSchema.parse(await invoke("workspace_select", { semesterId })),
  setSemesterStatus: async (
    id: string,
    status: "active" | "archived",
    expectedRevision: string,
  ) =>
    bootstrapSchema.parse(
      await invoke("semester_set_status", { id, status, expectedRevision }),
    ),
  search: async (query: string, scope: SearchScope, classId: string | null) =>
    searchHitSchema
      .array()
      .parse(await invoke("search_library", { query, scope, classId })),
  revealSource: async (classId: string, relativePath: string) => {
    await invoke("reveal_source", { classId, relativePath });
  },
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
  deleteClass: async (id: string) =>
    bootstrapSchema.parse(await invoke("delete_class", { id })),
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
  revealFolder: async (
    classId: string | null = null,
    semesterId: string | null = null,
  ) => {
    await invoke("reveal_folder", { classId, semesterId });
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
