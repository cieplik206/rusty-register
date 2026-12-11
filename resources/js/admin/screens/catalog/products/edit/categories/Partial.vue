<!-- Ported from resources/views/admin/catalog/products/edit/categories.html -->
<script setup lang="ts">
import VProductCategories from './VProductCategories.vue'
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <!-- Panel -->
    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
        <!-- Panel Header -->
        <p class="mb-4 flex justify-between text-base font-semibold text-gray-800 dark:text-white">
            {{ $t('admin::app.catalog.products.edit.categories.title') }}
    </p>

        <template v-for="(categoryId, idx1) in $values((partialScope.preservedCategoryIds))" :key="idx1">
    <input
                type="hidden"
                name="categories[]"
                :value="categoryId"
            />
        </template>
        <!-- Panel Content -->
        <div class="mb-5 text-sm text-gray-600 dark:text-gray-300">

            <v-product-categories />

        </div>

    </div>
</template>
