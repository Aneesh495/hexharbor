// A count change only edits the visible prefix, not temporarily hidden seats.
export type CaptainDraft = { name: string; kind: string };

export function retainHiddenCaptains(previous: CaptainDraft[], visible: CaptainDraft[]): CaptainDraft[] {
  return [...visible, ...previous.slice(visible.length)];
}
