<template>
  <section class="flex h-full min-h-0 flex-col bg-default">
    <header class="flex shrink-0 items-center justify-between gap-2 border-b border-default px-3 py-2.5">
      <div class="min-w-0">
        <div class="text-sm font-semibold text-highlighted">{{ t('translate.list.title') }}</div>
        <div class="text-[11px] text-muted">{{ t('translate.list.loaded', { count: items.length }) }}</div>
      </div>
      <UButton
        icon="i-lucide-refresh-cw"
        color="neutral"
        variant="ghost"
        size="xs"
        :aria-label="t('translate.list.refresh')"
        :title="t('translate.list.refreshTitle')"
        :loading="listLoading"
        @click="emit('reload')"
      />
    </header>

    <div ref="scrollEl" class="min-h-0 flex-1 overflow-y-auto overscroll-contain py-1.5">
      <div v-if="listLoading && items.length === 0" class="space-y-2 p-2">
        <USkeleton v-for="n in 7" :key="n" class="h-14 w-full rounded-lg" />
      </div>

      <div
        v-else-if="items.length === 0 && !pinnedItem"
        class="flex flex-col items-center gap-2 px-4 py-10 text-center"
      >
        <UIcon name="i-lucide-search-x" class="size-6 text-muted" />
        <p class="text-xs text-muted">{{ t('translate.list.empty') }}</p>
      </div>

      <template v-else>
        <div v-if="pinnedItem" class="px-1.5 pb-1">
          <button
            type="button"
            :data-unit-id="pinnedItem.unitId"
            class="pt-unit-row"
            :class="selectedUnitId === pinnedItem.unitId ? 'pt-unit-row-active' : ''"
            :aria-current="selectedUnitId === pinnedItem.unitId ? 'true' : undefined"
            @click="emit('select', pinnedItem.unitId)"
          >
            <span class="flex min-w-0 items-center gap-2">
              <span
                class="size-2 shrink-0 rounded-full"
                :class="unitStatusDotClass(pinnedItem.status)"
                aria-hidden="true"
              />
              <span class="pt-code min-w-0 flex-1 truncate text-xs font-medium text-default">
                {{ pinnedItem.key }}
              </span>
              <span class="shrink-0 text-[11px] text-muted">
                {{ unitStatusLabel(pinnedItem.status) }}
              </span>
            </span>
            <span class="line-clamp-2 text-xs leading-relaxed text-muted">{{ pinnedItem.sourceText }}</span>
            <span v-if="selectedNote" class="text-[11px] font-medium text-warning">{{ selectedNote }}</span>
          </button>
          <div class="mx-1 mt-1 border-t border-default" />
        </div>

        <div class="space-y-0.5 px-1.5">
          <button
            v-for="item in items"
            :key="item.unitId"
            type="button"
            :data-unit-id="item.unitId"
            class="pt-unit-row"
            :class="selectedUnitId === item.unitId ? 'pt-unit-row-active' : ''"
            :aria-current="selectedUnitId === item.unitId ? 'true' : undefined"
            @click="emit('select', item.unitId)"
          >
            <span class="flex min-w-0 items-center gap-2">
              <span
                class="size-2 shrink-0 rounded-full"
                :class="unitStatusDotClass(item.status)"
                :title="unitStatusLabel(item.status)"
                aria-hidden="true"
              />
              <span class="pt-code min-w-0 flex-1 truncate text-xs font-medium text-default">
                {{ item.key }}
              </span>
              <span class="max-w-24 shrink-0 truncate text-[11px] text-muted">
                {{ unitStatusLabel(item.status) }}
              </span>
            </span>
            <span class="line-clamp-2 text-xs leading-relaxed text-muted">{{ item.sourceText }}</span>
            <span
              v-if="selectedUnitId === item.unitId && selectedNote"
              class="text-[11px] font-medium text-warning"
            >
              {{ selectedNote }}
            </span>
          </button>
        </div>
      </template>

      <div v-if="nextCursor" class="px-1.5 pb-2 pt-1">
        <UButton
          block
          color="neutral"
          variant="ghost"
          size="xs"
          :loading="loadingMore"
          :label="t('translate.list.loadMore')"
          @click="emit('loadMore')"
        />
      </div>
      <div v-else-if="items.length > 0 && !listLoading" class="px-3 py-3 text-center text-[11px] text-muted">
        {{ t('translate.list.allLoaded') }}
      </div>
    </div>
  </section>
</template>

<script setup lang="ts">
import type { UnitListItem } from '~/types/api'
import { useI18n } from '~/i18n'
import { unitStatusDotClass, unitStatusLabel } from '~/utils/conditions'

const props = defineProps<{
  items: UnitListItem[]
  pinnedItem: UnitListItem | null
  selectedUnitId: string | null
  selectedNote: string
  listLoading: boolean
  loadingMore: boolean
  nextCursor: string | null
}>()

const emit = defineEmits<{
  select: [unitId: string]
  reload: []
  loadMore: []
}>()

const { t } = useI18n()

const scrollEl = ref<HTMLElement | null>(null)

function scrollSelectedIntoView() {
  const root = scrollEl.value
  const id = props.selectedUnitId
  if (!root || !id) return
  const escaped = typeof CSS !== 'undefined' && CSS.escape ? CSS.escape(id) : id
  root
    .querySelector<HTMLElement>(`[data-unit-id="${escaped}"]`)
    ?.scrollIntoView({ block: 'nearest' })
}

watch(
  () => [props.selectedUnitId, props.items.length, props.pinnedItem?.unitId] as const,
  async () => {
    await nextTick()
    scrollSelectedIntoView()
  }
)

onMounted(() => {
  scrollSelectedIntoView()
})
</script>
