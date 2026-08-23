export interface LanguageOption {
  value: string
  label: string
}

export const LANGUAGE_OPTIONS: LanguageOption[] = [
  { value: 'und', label: '未指定' },
  { value: 'zh', label: '中文' },
  { value: 'zh-Hans', label: '中文（简体）' },
  { value: 'zh-Hant', label: '中文（繁体）' },
  { value: 'ja', label: '日语' },
  { value: 'ko', label: '韩语' },
  { value: 'en', label: '英语' },
  { value: 'fr', label: '法语' },
  { value: 'de', label: '德语' },
  { value: 'es', label: '西班牙语' },
  { value: 'it', label: '意大利语' },
  { value: 'pt', label: '葡萄牙语' },
  { value: 'ru', label: '俄语' },
  { value: 'ar', label: '阿拉伯语' },
  { value: 'th', label: '泰语' },
  { value: 'vi', label: '越南语' },
  { value: 'id', label: '印尼语' },
  { value: 'ms', label: '马来语' },
  { value: 'uk', label: '乌克兰语' },
]
