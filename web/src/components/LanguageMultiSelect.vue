<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { LuCheck, LuChevronDown, LuSearch, LuX } from 'vue-icons-plus/lu'

import { LANGUAGE_OPTIONS } from './languages'

const props = defineProps<{
  modelValue: string[]
  label: string
}>()

const emit = defineEmits<{
  'update:modelValue': [value: string[]]
}>()

const root = ref<HTMLElement>()
const input = ref<HTMLInputElement>()
const open = ref(false)
const query = ref('')

const filteredOptions = computed(() => {
  const keyword = query.value.trim().toLowerCase()
  if (!keyword) return LANGUAGE_OPTIONS
  return LANGUAGE_OPTIONS.filter(
    (option) =>
      option.label.toLowerCase().includes(keyword) || option.value.toLowerCase().includes(keyword),
  )
})
const selectedLabels = computed(() =>
  props.modelValue.map(
    (value) => LANGUAGE_OPTIONS.find((option) => option.value === value)?.label ?? value,
  ),
)

function toggle(value: string) {
  emit(
    'update:modelValue',
    props.modelValue.includes(value)
      ? props.modelValue.filter((selected) => selected !== value)
      : [...props.modelValue, value],
  )
}

function addCustom() {
  const value = query.value.trim()
  if (value && !props.modelValue.includes(value))
    emit('update:modelValue', [...props.modelValue, value])
  query.value = ''
}

function remove(value: string) {
  emit(
    'update:modelValue',
    props.modelValue.filter((selected) => selected !== value),
  )
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Enter') {
    event.preventDefault()
    const option = filteredOptions.value[0]
    option ? toggle(option.value) : addCustom()
  }
  if (event.key === 'Escape') open.value = false
}

function onDocumentPointerDown(event: PointerEvent) {
  if (open.value && root.value && !root.value.contains(event.target as Node)) open.value = false
}

document.addEventListener('pointerdown', onDocumentPointerDown)
onBeforeUnmount(() => document.removeEventListener('pointerdown', onDocumentPointerDown))
</script>

<template>
  <div ref="root" class="language-multi-select" :class="{ 'is-open': open }">
    <button
      class="language-multi-select__trigger"
      type="button"
      :aria-label="label"
      :aria-expanded="open"
      @click="open = !open"
    >
      <span class="language-multi-select__value">{{
        selectedLabels.join('、') || '选择语言'
      }}</span>
      <LuChevronDown aria-hidden="true" />
    </button>
    <div
      v-if="open"
      class="language-multi-select__menu"
      role="listbox"
      :aria-label="label"
      aria-multiselectable="true"
    >
      <div class="language-multi-select__search">
        <LuSearch aria-hidden="true" />
        <input ref="input" v-model="query" :placeholder="`搜索${label}`" @keydown="onKeydown" />
      </div>
      <div v-if="modelValue.length" class="language-multi-select__selected">
        <span v-for="value in modelValue" :key="value">
          {{ LANGUAGE_OPTIONS.find((option) => option.value === value)?.label ?? value }}
          <button type="button" :aria-label="`移除${value}`" @click="remove(value)">
            <LuX aria-hidden="true" />
          </button>
        </span>
      </div>
      <button
        v-for="option in filteredOptions"
        :key="option.value"
        class="language-multi-select__option"
        :class="{ 'is-selected': modelValue.includes(option.value) }"
        type="button"
        role="option"
        :aria-selected="modelValue.includes(option.value)"
        @click="toggle(option.value)"
      >
        <span>{{ option.label }}</span>
        <code>{{ option.value }}</code>
        <LuCheck v-if="modelValue.includes(option.value)" aria-hidden="true" />
      </button>
      <button
        v-if="query.trim() && !LANGUAGE_OPTIONS.some((option) => option.value === query.trim())"
        class="language-multi-select__option language-multi-select__option--custom"
        type="button"
        @click="addCustom"
      >
        添加语言代码 <code>{{ query.trim() }}</code>
      </button>
    </div>
  </div>
</template>

<style scoped>
.language-multi-select {
  position: relative;
  min-width: 0;
}
.language-multi-select__trigger {
  width: 100%;
  min-height: 42px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  padding: 0 10px 0 11px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface-strong);
  color: var(--ink);
  font: inherit;
  font-size: 13px;
  text-align: left;
  cursor: pointer;
}
.language-multi-select.is-open .language-multi-select__trigger,
.language-multi-select__trigger:focus-visible {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--green-soft);
  outline: 0;
}
.language-multi-select__trigger > svg {
  width: 15px;
  height: 15px;
  flex: 0 0 auto;
  color: var(--text-tertiary);
  transition: transform 0.16s ease;
}
.language-multi-select.is-open .language-multi-select__trigger > svg {
  transform: rotate(180deg);
}
.language-multi-select__value {
  min-width: 0;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.language-multi-select__menu {
  position: absolute;
  z-index: 50;
  top: calc(100% + 6px);
  left: 0;
  width: max(100%, 230px);
  max-height: 260px;
  overflow-y: auto;
  padding: 5px;
  border: 1px solid var(--control-border);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 12px 28px var(--shadow);
}
.language-multi-select__search {
  min-height: 34px;
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 0 8px;
  border-bottom: 1px solid var(--line);
  color: var(--text-tertiary);
}
.language-multi-select__search svg {
  width: 14px;
  height: 14px;
}
.language-multi-select__search input {
  min-width: 0;
  flex: 1;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 11px;
  outline: 0;
}
.language-multi-select__selected {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  padding: 7px 3px;
  border-bottom: 1px solid var(--line);
}
.language-multi-select__selected > span {
  display: inline-flex;
  align-items: center;
  gap: 3px;
  padding: 3px 5px 3px 7px;
  border-radius: 5px;
  background: var(--green-soft);
  color: var(--accent);
  font-size: 10px;
  font-weight: 700;
}
.language-multi-select__selected button {
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: inherit;
  cursor: pointer;
}
.language-multi-select__selected button svg {
  width: 12px;
  height: 12px;
}
.language-multi-select__option {
  width: 100%;
  min-height: 34px;
  display: grid;
  grid-template-columns: minmax(0, 1fr) auto auto;
  align-items: center;
  gap: 8px;
  padding: 6px 8px;
  border: 0;
  border-radius: 6px;
  background: transparent;
  color: var(--text-secondary);
  font: inherit;
  font-size: 11px;
  text-align: left;
  cursor: pointer;
}
.language-multi-select__option:hover {
  background: var(--surface-hover);
}
.language-multi-select__option.is-selected {
  background: var(--green-soft);
  color: var(--accent);
  font-weight: 750;
}
.language-multi-select__option code {
  color: var(--text-tertiary);
  font-size: 10px;
}
.language-multi-select__option svg {
  width: 14px;
  height: 14px;
}
.language-multi-select__option--custom {
  grid-template-columns: auto auto;
  justify-content: start;
  color: var(--accent);
}
</style>
