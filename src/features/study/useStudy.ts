import { useCallback, useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { studyApi } from "../../lib/study";
import { errorMessage, nativeAvailable } from "../../lib/ipc";
import type { Study, Job } from "../../lib/study-contracts";
const empty: Study = {
  chapters: [],
  materials: [],
  propositions: [],
  chains: [],
  reviews: [],
};
export function useStudy(classId: string) {
  const [data, setData] = useState<Study>(empty);
  const [jobs, setJobs] = useState<Job[]>([]);
  const [error, setError] = useState("");
  const [loading, setLoading] = useState(true);
  const refresh = useCallback(async () => {
    try {
      const [data, jobs] = await Promise.all([
        studyApi.status(classId),
        studyApi.jobs(classId),
      ]);
      setData(data);
      setJobs(jobs);
      setError("");
    } catch (e) {
      setError(errorMessage(e));
    } finally {
      setLoading(false);
    }
  }, [classId]);
  useEffect(() => {
    void refresh();
    if (!nativeAvailable) return;
    let stopped = false;
    let release: (() => void) | undefined;
    const libraryRelease = listen("library://changed", () => void refresh());
    void listen<string>("study://changed", (e) => {
      if (e.payload === classId) void refresh();
    }).then((fn) => {
      if (stopped) fn();
      else release = fn;
    });
    return () => {
      stopped = true;
      release?.();
      void libraryRelease.then((fn) => fn());
    };
  }, [classId, refresh]);
  useEffect(() => {
    if (
      !jobs.some((j) => ["queued", "running", "canceling"].includes(j.status))
    )
      return;
    const timer = setInterval(() => void refresh(), 1800);
    return () => clearInterval(timer);
  }, [jobs, refresh]);
  return { data, setData, jobs, error, setError, loading, refresh };
}
