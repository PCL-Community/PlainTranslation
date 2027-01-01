<template>
  <UCard class="min-w-0">
    <template #header>
      <div class="flex items-center justify-between gap-2">
        <div>
          <div class="text-sm font-semibold text-default">条目列表</div>
          <div class="text-xs text-muted">共加载 {{ items.length }} 条</div>
        </div>
        <UButton
          icon="i-lucide-refresh-cw"
          color="neutral"
          variant="ghost"
          size="xs"
          aria-label="刷新列表"
          :loading="listLoading"
          @click="emit('reload')"
        />
      </div>
    </template>

    <div class="space-y-2">
      <div v-if="listLoading && items.length === 0" class="space-y-2">
        <USkeleton v-for="n in 6" :key="n" class="h-16 w-full" />
      </div>
      <div v-else-if="items.length === 0" class="py-6 text-center text-sm text-muted">
        当前筛选条件下没有条目。
      </div>
      <button
        v-for="item in items"
        :key="item.unitId"
        type="button"
        class="w-full rounded-lg border p-3 text-left transition-colors"
        :class="selectedUnitId === item.unitId ? 'border-primary bg-primary/5' : 'border-default hover:bg-elevated'"
        @click="emit('select', item.unitId)"
      >
        <div class="flex items-start justify-between gap-2">
          <span class="pt-code line-clamp-1 text-xs font-medium text-default">{{ item.key }}</span>
          <UBadge :color="unitStatusColor(item.status)" variant="subtle" size="sm">
            {{ unitStatusLabel(item.status) }}
          </UBadge>
        </div>
        <p class="line-clamp-2 pt-prose mt-1 text-xs text-muted">{{ item.sourceText }}</p>
      </button>
      <UButton
        v-if="nextCursor"
        block
        color="neutral"
        variant="subtle"
        size="sm"
        :loading="listLoading"
        label="加载更多"
        @click="emit('loadMore')"
      />
    </div>
  </UCard>
</template>

<script setup lang="ts">
import type { UnitListItem } from '~/types/api'
import { unitStatusColor, unitStatusLabel } from '~/utils/conditions'

defineProps<{
  items: UnitListItem[]
  selectedUnitId: string | null
  listLoading: boolean
  nextCursor: string | null
}>()

const emit = defineEmits<{
  select: [unitId: string]
  reload: []
  loadMore: []
}>()
</script>
