type Props = { text?: string; withEqualizer: boolean };

export function ReplyLine({ text, withEqualizer }: Props) {
  const classes = [
    "reply",
    withEqualizer ? "reply--with-eq" : "",
    text ? "" : "reply--empty",
  ].join(" ");

  return (
    <p className={classes} title={text}>
      &gt; {text ?? "no reply yet"}
      <span className="reply__cursor" aria-hidden="true">
        ▌
      </span>
    </p>
  );
}
