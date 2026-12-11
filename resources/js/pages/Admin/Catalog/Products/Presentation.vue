<script setup lang="ts">
import { computed, ref } from 'vue'
import { $route, $t } from '@admin/runtime'
import DetailPage from '@admin/components/page/DetailPage.vue'
import { SELECT_CLASS } from '@admin/components/ui/variants'
import FamilyEditor from '@admin/screens/catalog/products/presentation/FamilyEditor.vue'
import SizeTableEditor from '@admin/screens/catalog/products/presentation/SizeTableEditor.vue'
import type { Family, SizeTable } from '@admin/screens/catalog/products/presentation/types'

const props = defineProps<{
    product: { id: number; sku: string; parent_id?: number | null }
    locales: { code: string; name: string }[]
    initialLocale: string
    family: Family | null
    familyRevision: string
    tables: Record<string, SizeTable>
    chartRevision: string
}>()
const locale = ref(props.locales.find(l => l.code === props.initialLocale)?.code ?? props.locales[0]?.code ?? '')
const family = ref(props.family)
const familyRevision = ref(props.familyRevision)
const tables = ref(props.tables)
const chartRevision = ref(props.chartRevision)
const familyDirty = ref(false)
const chartDirty = ref(false)
const familyBusy = ref(false)
const chartBusy = ref(false)
const title = computed(() => $t('admin::app.catalog.presentation.title') + ' · ' + props.product.sku)

function switchLocale(event: Event) {
    const select = event.target as HTMLSelectElement
    if ((familyDirty.value || chartDirty.value) && !window.confirm($t('admin::app.catalog.presentation.discard'))) {
        select.value = locale.value
        return
    }
    locale.value = select.value
    familyDirty.value = chartDirty.value = false
}
function savedFamily(value: Family | null, revision: string) {
    family.value = value
    familyRevision.value = revision
    familyDirty.value = false
}
function savedTables(value: Record<string, SizeTable>, revision: string) {
    tables.value = value
    chartRevision.value = revision
    chartDirty.value = false
}
</script>

<template>
    <DetailPage :title="title" :back-url="$route('admin.catalog.products.edit', product.id)">
        <template #toolbar>
            <label class="inline-flex items-center gap-2">
                {{ $t('admin::app.catalog.presentation.language') }}
                <select :class="SELECT_CLASS" :value="locale" :disabled="familyBusy || chartBusy" @change="switchLocale">
                    <option v-for="l in locales" :key="l.code" :value="l.code">{{ l.name }}</option>
                </select>
            </label>
        </template>
        <FamilyEditor v-if="!product.parent_id" :key="'family-' + locale" :product="product" :family="family"
            :revision="familyRevision" :locale="locale" @saved="savedFamily" @dirty="familyDirty = true" @busy="familyBusy = $event" />
        <SizeTableEditor :key="'chart-' + locale" :product-id="product.id" :table="tables[locale]" :locale="locale"
            :revision="chartRevision" @saved="savedTables" @dirty="chartDirty = true" @busy="chartBusy = $event" />
    </DetailPage>
</template>
