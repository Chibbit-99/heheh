import type { Session } from 'electron'

/** What the padlock says about a site's certificate. */
export interface CertificateSummary {
  issuer: string
  subject: string
  /** Milliseconds since 1970. */
  validFrom: number
  validTo: number
}

const MAX_HOSTS = 500
const seen = new Map<string, CertificateSummary>()
const watched = new WeakSet<Session>()

/**
 * Notes each site's certificate as Chromium checks it, for the padlock. Chromium's own verdict is
 * kept (-3), so nothing about which certificates are trusted changes. Only the newest 500 hosts are
 * remembered, in memory, for this run.
 */
export function watchCertificates(target: Session): void {
  if (watched.has(target)) return
  watched.add(target)
  target.setCertificateVerifyProc((request, callback) => {
    const { certificate, hostname } = request
    seen.delete(hostname)
    seen.set(hostname, {
      issuer: certificate.issuer?.organizations?.[0] || certificate.issuer?.commonName || certificate.issuerName,
      subject: certificate.subject?.commonName || certificate.subjectName,
      validFrom: certificate.validStart * 1000,
      validTo: certificate.validExpiry * 1000
    })
    if (seen.size > MAX_HOSTS) seen.delete(seen.keys().next().value!)
    callback(-3)
  })
}

export const certificateOf = (host: string): CertificateSummary | null => seen.get(host) ?? null
