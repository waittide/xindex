/** 秒 → 时:分:秒（HH:MM:SS，两位补零）；非法值返回空字符串 */
export function formatDuration(seconds: number | null | undefined): string {
  if (seconds == null || !Number.isFinite(seconds) || seconds < 0) return ''
  const total = Math.floor(seconds)
  const hours = Math.floor(total / 3600)
  const minutes = Math.floor((total % 3600) / 60)
  const secs = total % 60
  return [hours, minutes, secs].map((value) => String(value).padStart(2, '0')).join(':')
}

/** 时:分:秒 → 秒；格式非法返回 null（允许 0-999 小时，分秒 00-59） */
export function parseDuration(text: string): number | null {
  const match = text.trim().match(/^(\d{1,3}):([0-5]\d):([0-5]\d)$/)
  if (!match) return null
  return Number(match[1]) * 3600 + Number(match[2]) * 60 + Number(match[3])
}
