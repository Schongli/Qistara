/** Whether a server's address stays inside your own network (or a VPN like Tailscale's), where http:// is usual. */
export function isLan(address: string): boolean {
  let h: string
  try {
    h = new URL(address).hostname.replace(/^\[|\]$/g, '')
  } catch {
    return false
  }
  if (h === 'localhost' || /\.(local|lan|home|internal|home\.arpa)$/.test(h) || (!h.includes('.') && !h.includes(':'))) return true
  const [a, b] = /^\d+(\.\d+){3}$/.test(h) ? h.split('.').map(Number) : []
  if (a !== undefined) return a === 127 || a === 10 || (a === 192 && b === 168) || (a === 172 && b >= 16 && b < 32) || (a === 169 && b === 254) || (a === 100 && b >= 64 && b < 128)
  return h === '::1' || /^(fe[89ab]|f[cd])/.test(h) && h.includes(':')
}
