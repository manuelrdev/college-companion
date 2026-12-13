import { useRef, useState } from "react";
import { ImagePlus, Trash2 } from "lucide-react";
import {
  academicLevels,
  levelLabels,
  type ProfileInput,
} from "../../lib/contracts";
import { AVATAR_TYPES, avatarFromFile } from "../../lib/avatar";

/** Choose, preview and remove a 192×192 profile picture. */
export function ProfilePicturePicker({
  name,
  value,
  onChange,
}: {
  name: string;
  value: string | null | undefined;
  onChange: (value: string) => void;
}) {
  const input = useRef<HTMLInputElement>(null);
  const [error, setError] = useState("");
  const [working, setWorking] = useState(false);
  async function choose(file: File | undefined) {
    if (!file) return;
    setWorking(true);
    setError("");
    try {
      onChange(await avatarFromFile(file));
    } catch (e) {
      setError(
        e instanceof Error ? e.message : "That image could not be used.",
      );
    } finally {
      setWorking(false);
      if (input.current) input.current.value = "";
    }
  }
  return (
    <div className="avatar-picker">
      <span className="avatar-preview" aria-hidden="true">
        {value ? (
          <img src={value} alt="" />
        ) : (
          name.trim().charAt(0).toUpperCase() || "?"
        )}
      </span>
      <div>
        <span className="avatar-picker-label">
          Profile picture <span className="optional">optional</span>
        </span>
        <div className="avatar-picker-actions">
          <button
            type="button"
            className="button ghost small"
            disabled={working}
            onClick={() => input.current?.click()}
          >
            <ImagePlus size={14} />
            {working ? "Preparing…" : value ? "Change photo" : "Choose photo"}
          </button>
          {value && (
            <button
              type="button"
              className="button ghost small"
              disabled={working}
              onClick={() => onChange("")}
            >
              <Trash2 size={14} />
              Remove
            </button>
          )}
        </div>
        <small>Cropped to a circle and synced with your library.</small>
        {error && (
          <p className="notice error" role="alert">
            {error}
          </p>
        )}
      </div>
      <input
        ref={input}
        type="file"
        hidden
        aria-label="Profile picture file"
        accept={AVATAR_TYPES.join(",")}
        onChange={(e) => void choose(e.target.files?.[0])}
      />
    </div>
  );
}

export function ProfileFields({
  value,
  onChange,
  preferences = false,
  website = true,
}: {
  value: ProfileInput;
  onChange: (value: ProfileInput) => void;
  preferences?: boolean;
  website?: boolean;
}) {
  return (
    <div className="form-fields">
      {!preferences ? (
        <>
          <ProfilePicturePicker
            name={value.name}
            value={value.avatarDataUrl}
            onChange={(avatarDataUrl) => onChange({ ...value, avatarDataUrl })}
          />
          <label>
            Your name
            <input
              autoFocus
              autoComplete="given-name"
              value={value.name}
              maxLength={80}
              placeholder="What should we call you?"
              required
              onChange={(e) => onChange({ ...value, name: e.target.value })}
            />
          </label>
          <label>
            Major or area of study
            <input
              value={value.majorOrCourse}
              maxLength={120}
              placeholder="e.g. Computer Science, Nursing, or Physics"
              required
              onChange={(e) =>
                onChange({ ...value, majorOrCourse: e.target.value })
              }
            />
          </label>
          <label>
            Academic level
            <select
              value={value.academicLevel}
              onChange={(e) =>
                onChange({
                  ...value,
                  academicLevel: e.target
                    .value as ProfileInput["academicLevel"],
                })
              }
            >
              {academicLevels.map((level) => (
                <option key={level} value={level}>
                  {levelLabels[level]}
                </option>
              ))}
            </select>
          </label>
          {website && (
            <label>
              School website URL <span className="optional">optional</span>
              <input
                type="url"
                value={value.schoolWebsiteUrl ?? ""}
                maxLength={2048}
                placeholder="https://www.university.edu"
                onChange={(e) =>
                  onChange({ ...value, schoolWebsiteUrl: e.target.value })
                }
              />
            </label>
          )}
        </>
      ) : (
        <>
          <label>
            How do you like explanations?
            <select
              value={value.learningPreferences.explanationStyle}
              onChange={(e) =>
                onChange({
                  ...value,
                  learningPreferences: {
                    ...value.learningPreferences,
                    explanationStyle: e.target
                      .value as ProfileInput["learningPreferences"]["explanationStyle"],
                  },
                })
              }
            >
              <option value="balanced">
                A balance of intuition and detail
              </option>
              <option value="step-by-step">
                Walk me through it step by step
              </option>
              <option value="visual">Start with visual examples</option>
              <option value="concise">Keep it clear and concise</option>
            </select>
          </label>
          <label>
            Math and code depth
            <select
              value={value.learningPreferences.depth}
              onChange={(e) =>
                onChange({
                  ...value,
                  learningPreferences: {
                    ...value.learningPreferences,
                    depth: e.target
                      .value as ProfileInput["learningPreferences"]["depth"],
                  },
                })
              }
            >
              <option value="foundations">Build from the foundations</option>
              <option value="balanced">Balance foundations and depth</option>
              <option value="in-depth">Go into the details</option>
            </select>
          </label>
          <label>
            Preferred practice
            <select
              value={value.learningPreferences.quizStyle}
              onChange={(e) =>
                onChange({
                  ...value,
                  learningPreferences: {
                    ...value.learningPreferences,
                    quizStyle: e.target
                      .value as ProfileInput["learningPreferences"]["quizStyle"],
                  },
                })
              }
            >
              <option value="mixed">A mix of question types</option>
              <option value="short-answer">Explain in my own words</option>
              <option value="multiple-choice">Multiple-choice questions</option>
            </select>
          </label>
        </>
      )}
    </div>
  );
}
