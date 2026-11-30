import type { DownloadInfo } from './library'

/** 1.4 MB, 820 KB: two figures are plenty for a glance. */
export function shortBytes(count: number): string {
  if (count < 1024) return `${count} B`
  const units = ['KB', 'MB', 'GB', 'TB']
  let value = count / 1024
  let unit = 0
  while (value >= 1024 && unit < units.length - 1) {
    value /= 1024
    unit++
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`
}

const timeLeft = (seconds: number) => (seconds < 60 ? `${Math.max(1, Math.round(seconds))} s left` : seconds < 3600 ? `${Math.round(seconds / 60)} min left` : `${Math.round(seconds / 3600)} h left`)

/** What a download's row says under its name: how far, how fast and how long, or how it ended. */
export function downloadLine(download: Pick<DownloadInfo, 'state' | 'receivedBytes' | 'totalBytes' | 'speed'>): string {
  const { state, receivedBytes, totalBytes, speed } = download
  if (state === 'completed') return `${shortBytes(totalBytes || receivedBytes)} · Done`
  if (state === 'cancelled') return 'Cancelled'
  if (state === 'interrupted') return 'Failed. Try again from the page.'
  const sofar = totalBytes > 0 ? `${shortBytes(receivedBytes)} of ${shortBytes(totalBytes)}` : shortBytes(receivedBytes)
  if (state === 'paused') return `${sofar} · Paused`
  const rate = speed && speed > 0 ? ` · ${shortBytes(speed)}/s` : ''
  const left = speed && speed > 0 && totalBytes > 0 ? ` · ${timeLeft((totalBytes - receivedBytes) / speed)}` : ''
  return `${sofar}${rate}${left}`
}
