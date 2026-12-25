// What went wrong, for the screen. Rust commands fail with a sentence in English: here it's said in the interface's
// language (id.ts holds the sentences; id.test.ts checks that Rust still says them that way).
import { tx } from './i18n.svelte'

/** Sentences with a part that changes: Rust's `{}` and `{name}` are {0}, {1}… here. */
export const PARTS = [
  "Can't reach the server: {0}", 'The server answered {0}.', 'The service answered {0}. Try again later.', "Port {0} can't be used ({1}). Pick another one.",
  'Apple Music error {0}.', 'Spotify is limiting requests. Try again in {0} seconds.', 'Tidal refused ({0}). Check the scopes of your developer app.',
  'Spotify refused ({0}). Check that your Spotify account is listed under User Management in your developer app.', 'Port {0} is in use by another program; close it and try again.',
  "{0} of {1} songs couldn't be saved. {2}", 'YT Music refused the request ({0}).', "Couldn't fetch the model: {0}", 'Choose a .{0} file.', 'Backups are saved as .{0} files.',
]
const shapes = PARTS.map((p) => [p, new RegExp(`^${p.split(/\{\d\}/).map((s) => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('([\\s\\S]*?)')}$`)] as const)

export function why(e: unknown): string {
  const text = e instanceof Error ? e.message : String(e)
  for (const [said, shape] of shapes) {
    const m = shape.exec(text)
    // (what's put in may be one of these sentences itself)
    if (m) return tx(said, ...m.slice(1).map((p) => tx(p)))
  }
  return tx(text)
}
