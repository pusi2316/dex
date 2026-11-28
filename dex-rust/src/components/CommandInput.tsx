import { useState } from "react";

type Props = { onSubmit: (text: string) => void; disabled: boolean };

export function CommandInput({ onSubmit, disabled }: Props) {
  const [value, setValue] = useState("");

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    const text = value.trim();
    if (!text || disabled) return;
    setValue("");
    onSubmit(text);
  }

  return (
    <form className="command" onSubmit={handleSubmit}>
      <span className="command__prompt" aria-hidden="true">
        &gt;_
      </span>
      <label htmlFor="dex-input" className="sr-only">
        Message Dex
      </label>
      <input
        id="dex-input"
        className="command__input"
        value={value}
        onChange={(e) => setValue(e.target.value)}
        placeholder="awaiting input"
        disabled={disabled}
        autoComplete="off"
      />
      <button
        type="submit"
        className="command__send"
        aria-label="Send"
        disabled={disabled}
      >
        <svg
          width="14"
          height="14"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.8"
          strokeLinecap="square"
          aria-hidden="true"
        >
          <path d="M5 12h14M13 6l6 6-6 6" />
        </svg>
      </button>
    </form>
  );
}
