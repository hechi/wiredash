"use client";

import { CommandBlock, CopyButton } from "./CommandBlock";
import { Button, Modal } from "./ui";

/** Shows a one-time link (invite or password reset) with a copy button. */
export function LinkModal({
  eyebrow,
  title,
  note,
  link,
  onClose,
}: {
  eyebrow: string;
  title: string;
  note: string;
  link: string;
  onClose: () => void;
}) {
  return (
    <Modal
      title={title}
      eyebrow={<span className="font-mono text-[11px] tracking-[1.5px] text-green">● {eyebrow}</span>}
      width={640}
      tone="green"
    >
      <span className="-mt-3 text-[12px] text-amber">{note}</span>
      <CommandBlock text={link} />
      <div className="flex gap-3">
        <CopyButton text={link} label="COPY LINK" variant="primary" />
        <Button variant="ghost" onClick={onClose}>
          DONE
        </Button>
      </div>
    </Modal>
  );
}
