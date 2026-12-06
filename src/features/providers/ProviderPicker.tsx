import { useEffect, useRef, useState } from "react";
import { Check, Search, X } from "lucide-react";
import { apiProviderIds, providerNames, type Provider } from "../../lib/ai";
const keyNames: Partial<Record<Provider, string>> = {
  openai: "OPENAI_API_KEY",
  anthropic: "ANTHROPIC_API_KEY",
  gemini: "GEMINI_API_KEY",
};
export function ProviderPicker({
  connected,
  onSelect,
  onClose,
}: {
  connected: Provider[];
  onSelect: (provider: Provider) => void;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const search = useRef<HTMLInputElement>(null);
  useEffect(() => {
    search.current?.focus();
  }, []);
  const choices = apiProviderIds
    .filter((id) =>
      `${providerNames[id]} ${id} ${keyNames[id]}`
        .toLowerCase()
        .includes(query.toLowerCase().trim()),
    )
    .sort((a, b) => providerNames[a].localeCompare(providerNames[b]));
  return (
    <div
      className="provider-picker"
      role="region"
      aria-label="Choose a provider"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault();
          event.stopPropagation();
          onClose();
        }
      }}
    >
      <div className="provider-picker-search">
        <Search size={15} />
        <input
          ref={search}
          aria-label="Search providers"
          placeholder="Search providers…"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
        />
        <button
          className="icon-button"
          aria-label="Close provider list"
          onClick={onClose}
        >
          <X size={14} />
        </button>
      </div>
      <div className="provider-picker-list">
        {choices.map((id) => (
          <button
            key={id}
            className="provider-picker-item"
            aria-label={`Add ${providerNames[id]}`}
            onClick={() => onSelect(id)}
          >
            <span>
              {providerNames[id]}
              {connected.includes(id) && (
                <Check size={12} aria-label="Connected" />
              )}
            </span>
            <code>{keyNames[id]}</code>
          </button>
        ))}
        {!choices.length && (
          <p className="provider-picker-empty">No providers match “{query}”.</p>
        )}
      </div>
    </div>
  );
}
