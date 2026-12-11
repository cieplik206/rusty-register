<!-- Ported from resources/views/admin/catalog/products/edit/inventories.html -->
<script setup lang="ts">
import VInventories from './VInventories.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <v-inventories>
        <!-- Panel Content -->
        <div class="mb-5 text-sm text-gray-600 dark:text-gray-300">
            <div class="relative mb-2.5 flex items-center">
                <span class="inline-block rounded-full bg-yellow-500 p-1.5 ltr:mr-1.5 rtl:ml-1.5"></span>

                {{ $t('admin::app.catalog.products.edit.inventories.pending-ordered-qty', { 'qty': ((((partialScope.product !== undefined) && !(partialScope.product == null)) && (partialScope.product?.ordered_inventories !== undefined)) && !(partialScope.product?.ordered_inventories == null) ? ($first($list($map(partialScope.product?.ordered_inventories, { attribute: 'qty' }))) ?? 0) : 0) }) }}
                <i class="icon-information peer rounded-full bg-gray-700 text-lg font-bold text-white transition-all hover:bg-gray-800 ltr:ml-2.5 rtl:mr-2.5"></i>

                <div class="absolute bottom-6 hidden rounded-lg bg-black p-2.5 text-sm italic text-white opacity-80 peer-hover:block">
                    {{ $t('admin::app.catalog.products.edit.inventories.pending-ordered-qty-info') }}
    </div>
            </div>
        </div>

        <template v-for="(inventorySource, idx1) in $iter(partialScope.activeInventorySources)" :key="idx1">
            <FormField>
                <FormLabel >
                    {{ inventorySource?.name }}
                </FormLabel>
                <FormControl type="text" :name="$cat('inventories[', inventorySource?.id, ']')" rules="numeric|min:0" :value="(($truthy($old($cat('inventories[', inventorySource?.id, ']'))) ? $old($cat('inventories[', inventorySource?.id, ']')) : ((((partialScope.product !== undefined) && !(partialScope.product == null)) && (partialScope.product?.inventories !== undefined)) && !(partialScope.product?.inventories == null) ? ($first($list($map($selectattr(partialScope.product?.inventories, 'inventory_source_id', 'equalto', inventorySource?.id), { attribute: 'qty' }))) ?? 0) : 0)))" :label="inventorySource?.name" />
                <FormError :control-name="$cat('inventories[', inventorySource?.id, ']')" />
    </FormField>
    </template></v-inventories>
</template>
