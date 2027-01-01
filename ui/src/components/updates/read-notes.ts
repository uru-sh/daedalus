import { fetchUpdateNotes } from '../../server/updates'

export type Notes = Awaited<ReturnType<typeof fetchUpdateNotes>>

/** Read once while the page is open: going back to one does not ask again. */
const read = new Map<string, Notes>()
const asked = new Map<string, Promise<Notes>>()

export const notesKept = (container: string): Notes | undefined => read.get(container)

/** What is new in one. Two who ask at once share the answer; a failed one is asked again. */
export function readNotes(container: string): Promise<Notes> {
  const going = asked.get(container)
  if (going !== undefined) return going
  const answer = fetchUpdateNotes({ data: { container } })
    .then((notes) => {
      read.set(container, notes)
      return notes
    })
    .finally(() => asked.delete(container))
  asked.set(container, answer)
  return answer
}
