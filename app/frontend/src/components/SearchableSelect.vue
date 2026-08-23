<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { LuCheck, LuChevronDown, LuSearch } from 'vue-icons-plus/lu'

export interface SelectOption {
  value: string
  label: string
  disabled?: boolean
}

const props = withDefaults(
  defineProps<{
    modelValue: string
    options: SelectOption[]
    label: string
    placeholder?: string
    searchable?: boolean
    showSearchIcon?: boolean
    allowCustom?: boolean
    disabled?: boolean
    emptyText?: string
  }>(),
  {
    placeholder: '选择选项',
    searchable: false,
    showSearchIcon: true,
    allowCustom: false,
    disabled: false,
    emptyText: '没有匹配项',
  },
)

const emit = defineEmits<{
  'update:modelValue': [value: string]
}>()

const root = ref<HTMLElement>()
const input = ref<HTMLInputElement>()
const open = ref(false)
const query = ref('')
const highlightedIndex = ref(-1)

const selectedOption = computed(() =>
  props.options.find((option) => option.value === props.modelValue),
)
const filteredOptions = computed(() => {
  if (!props.searchable) return props.options
  const keyword = query.value.trim().toLowerCase()
  if (!keyword) return props.options
  return props.options.filter(
    (option) =>
      option.label.toLowerCase().includes(keyword) || option.value.toLowerCase().includes(keyword),
  )
})
const inputValue = computed(() =>
  open.value && props.searchable ? query.value : (selectedOption.value?.label ?? props.modelValue),
)
const canAddCustom = computed(
  () =>
    props.allowCustom &&
    Boolean(query.value.trim()) &&
    !props.options.some((option) => option.value === query.value.trim()),
)

function openMenu() {
  if (props.disabled) return
  if (!open.value && props.searchable) query.value = ''
  open.value = true
  highlightedIndex.value = Math.max(
    filteredOptions.value.findIndex((option) => option.value === props.modelValue),
    0,
  )
}

function closeMenu(commit = false) {
  if (commit && canAddCustom.value) emit('update:modelValue', query.value.trim())
  open.value = false
  highlightedIndex.value = -1
  void nextTick(() => {
    query.value = ''
  })
}

function selectOption(option: SelectOption) {
  if (option.disabled) return
  emit('update:modelValue', option.value)
  closeMenu()
}

function moveHighlight(direction: 1 | -1) {
  const { length } = filteredOptions.value
  if (!length) return
  highlightedIndex.value = (highlightedIndex.value + direction + length) % length
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
    event.preventDefault()
    if (!open.value) openMenu()
    moveHighlight(event.key === 'ArrowDown' ? 1 : -1)
    return
  }
  if (event.key === 'Enter') {
    event.preventDefault()
    const option = filteredOptions.value[highlightedIndex.value]
    option ? selectOption(option) : closeMenu(true)
    return
  }
  if (event.key === 'Escape') {
    event.preventDefault()
    closeMenu()
  }
}

function onInput(event: Event) {
  query.value = (event.target as HTMLInputElement).value
  openMenu()
}
function toggleMenu() {
  if (open.value) {
    closeMenu()
  } else if (props.searchable) {
    input.value?.focus()
  } else {
    openMenu()
  }
}

function onDocumentPointerDown(event: PointerEvent) {
  if (open.value && root.value && !root.value.contains(event.target as Node)) closeMenu(true)
}

watch(
  () => props.modelValue,
  () => {
    if (!open.value) query.value = ''
  },
)

document.addEventListener('pointerdown', onDocumentPointerDown)
onBeforeUnmount(() => document.removeEventListener('pointerdown', onDocumentPointerDown))
</script>

<template>
  <div ref="root" class="searchable-select" :class="{ 'is-open': open, 'is-disabled': disabled }">
    <div class="searchable-select__control">
      <LuSearch
        v-if="searchable && open && showSearchIcon"
        class="searchable-select__search"
        aria-hidden="true"
      />
      <input
        v-if="searchable"
        ref="input"
        :aria-label="label"
        autocomplete="off"
        :placeholder="placeholder"
        :value="inputValue"
        :disabled="disabled"
        @focus="openMenu"
        @input="onInput"
        @keydown="onKeydown"
      />
      <button
        v-else
        class="searchable-select__value"
        type="button"
        :aria-label="label"
        :disabled="disabled"
        @click="openMenu"
      >
        {{ inputValue || placeholder }}
      </button>
      <button
        class="searchable-select__toggle"
        type="button"
        :aria-label="`打开${label}选项`"
        :disabled="disabled"
        @click="toggleMenu"
      >
        <LuChevronDown aria-hidden="true" />
      </button>
    </div>
    <div v-if="open" class="searchable-select__menu" role="listbox" :aria-label="label">
      <button
        v-for="(option, index) in filteredOptions"
        :key="option.value"
        class="searchable-select__option"
        :class="{
          'is-selected': option.value === modelValue,
          'is-highlighted': index === highlightedIndex,
        }"
        type="button"
        role="option"
        :aria-selected="option.value === modelValue"
        :disabled="option.disabled"
        @mousedown.prevent="selectOption(option)"
        @mouseenter="highlightedIndex = option.disabled ? highlightedIndex : index"
      >
        <span>{{ option.label }}</span>
        <code v-if="searchable">{{ option.value }}</code>
        <LuCheck v-if="option.value === modelValue" aria-hidden="true" />
      </button>
      <button
        v-if="canAddCustom"
        class="searchable-select__option searchable-select__option--custom"
        type="button"
        @mousedown.prevent="closeMenu(true)"
      >
        使用 <code>{{ query.trim() }}</code>
      </button>
      <p v-if="filteredOptions.length === 0 && !canAddCustom" class="searchable-select__empty">
        {{ emptyText }}
      </p>
    </div>
  </div>
</template>

<style scoped>
.searchable-select {
  position: relative;
  min-width: 0;
}
.searchable-select__control {
  min-height: 38px;
  display: flex;
  align-items: center;
  gap: 8px;
  padding-left: 11px;
  border: 1px solid var(--control-border);
  border-radius: 9px;
  background: var(--surface-strong);
  transition:
    border-color 0.16s ease,
    box-shadow 0.16s ease;
}
.searchable-select.is-open .searchable-select__control,
.searchable-select__control:focus-within {
  border-color: var(--accent);
  box-shadow: 0 0 0 3px var(--green-soft);
}
.searchable-select__search {
  width: 15px;
  height: 15px;
  flex: 0 0 auto;
  color: var(--text-tertiary);
}
.searchable-select input {
  min-width: 0;
  flex: 1;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 11px;
  outline: 0;
}
.searchable-select__value {
  min-width: 0;
  flex: 1;
  align-self: stretch;
  overflow: hidden;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--ink);
  font: inherit;
  font-size: 11px;
  text-align: left;
  text-overflow: ellipsis;
  white-space: nowrap;
  cursor: pointer;
}
.searchable-select__toggle {
  width: 36px;
  align-self: stretch;
  display: grid;
  place-items: center;
  padding: 0;
  border: 0;
  background: transparent;
  color: var(--text-tertiary);
  cursor: pointer;
}
.searchable-select__value:disabled,
.searchable-select__toggle:disabled {
  cursor: not-allowed;
}
.searchable-select__toggle svg {
  width: 15px;
  height: 15px;
  transition: transform 0.16s ease;
}
.searchable-select.is-open .searchable-select__toggle svg {
  transform: rotate(180deg);
}
.searchable-select__menu {
  position: absolute;
  z-index: 50;
  top: calc(100% + 6px);
  left: 0;
  width: max(100%, 180px);
  max-height: 240px;
  overflow-y: auto;
  padding: 5px;
  border: 1px solid var(--control-border);
  border-radius: 10px;
  background: var(--surface);
  box-shadow: 0 12px 28px var(--shadow);
}
.searchable-select__option {
  width: 100%;
  min-height: 32px;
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
  font-size: 10px;
  text-align: left;
  cursor: pointer;
}
.searchable-select__option:hover,
.searchable-select__option.is-highlighted {
  background: var(--surface-hover);
}
.searchable-select__option.is-selected {
  background: var(--green-soft);
  color: var(--accent);
  font-weight: 750;
}
.searchable-select__option:disabled {
  opacity: 0.45;
  cursor: not-allowed;
}
.searchable-select__option code {
  color: var(--text-tertiary);
  font-size: 9px;
}
.searchable-select__option svg {
  width: 14px;
  height: 14px;
}
.searchable-select__option--custom {
  grid-template-columns: auto;
  justify-content: start;
  color: var(--accent);
}
.searchable-select__empty {
  margin: 0;
  padding: 10px;
  color: var(--text-tertiary);
  font-size: 10px;
}
</style>
