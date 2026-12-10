import { useEffect, useState } from "react";
import { Copy, Laptop, Link } from "lucide-react";
import { transferApi } from "../../lib/transfer";
import { errorMessage } from "../../lib/ipc";

export function SyncSetupSource({
  disabled,
  onBusy,
  onConfigured,
}: {
  disabled: boolean;
  onBusy: (busy: boolean) => void;
  onConfigured: () => Promise<void>;
}) {
  const [offer, setOffer] = useState<{
    codes: string[];
    expires: number;
  } | null>(null);
  const [remaining, setRemaining] = useState(0);
  const [error, setError] = useState("");
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!offer) return;
    const tick = () =>
      setRemaining(Math.max(0, Math.ceil((offer.expires - Date.now()) / 1000)));
    tick();
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [offer]);
  async function showCode() {
    onBusy(true);
    setError("");
    setCopied(false);
    try {
      const next = await transferApi.setupOffer();
      setOffer({
        codes: next.codes,
        expires: Date.now() + next.expiresInSeconds * 1000,
      });
      await onConfigured();
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      onBusy(false);
    }
  }
  async function revoke() {
    onBusy(true);
    setError("");
    try {
      await transferApi.setupRevoke();
      setOffer(null);
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      onBusy(false);
    }
  }
  return (
    <div className="feature-card sync-setup-source">
      <h4>
        <Laptop size={18} /> Sync to a new computer
      </h4>
      <p>
        On your Windows computer’s welcome page, choose{" "}
        <strong>Sync from other computer</strong>. Enter the setup code shown
        here to copy your full library and pair the computers for future
        changes.
      </p>
      <p className="muted">
        Keep both apps open on the same private network. This enables
        local-network sync for this library. Documents, notes, chats, profile,
        and themes transfer; provider sign-ins stay on each computer. No paid
        service is added.
      </p>
      <div className="button-row">
        <button
          className="button primary"
          disabled={disabled}
          onClick={() => void showCode()}
        >
          <Link size={15} />
          {offer ? "Show a new setup code" : "Show setup code"}
        </button>
        {offer && (
          <button
            className="button secondary"
            disabled={disabled}
            onClick={() => void revoke()}
          >
            Revoke setup code
          </button>
        )}
      </div>
      {offer && remaining > 0 && (
        <div className="pairing-code setup-connection-code">
          <label>
            Setup code{" "}
            <input
              readOnly
              value={offer.codes[0]}
              aria-label="Setup code"
              onFocus={(event) => event.target.select()}
            />
          </label>
          <button
            className="button secondary small"
            disabled={disabled}
            onClick={() =>
              void navigator.clipboard
                .writeText(offer.codes[0])
                .then(() => setCopied(true))
                .catch(() =>
                  setError("Select the setup code and copy it manually."),
                )
            }
          >
            <Copy size={14} />
            {copied ? "Copied" : "Copy code"}
          </button>
          <span>
            Expires in {remaining}s · one computer only. Share only with your
            own computer.
          </span>
          {offer.codes.length > 1 && (
            <details>
              <summary>Other network addresses</summary>
              <p>
                If the first code cannot connect, try a code for another local
                interface:
              </p>
              {offer.codes.slice(1).map((code) => (
                <code key={code}>{code}</code>
              ))}
            </details>
          )}
        </div>
      )}
      {offer && remaining === 0 && (
        <p role="status">
          This code has expired or may already have been used. Show a new code
          if setup has not started.
        </p>
      )}
      {error && (
        <div className="notice error" role="alert">
          {error}
        </div>
      )}
    </div>
  );
}
