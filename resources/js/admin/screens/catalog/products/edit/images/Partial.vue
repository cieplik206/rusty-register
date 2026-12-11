<!-- Ported from resources/views/admin/catalog/products/edit/images.html -->
<script setup lang="ts">
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))
</script>

<template>
    <div class="box-shadow relative rounded-sm bg-white p-4 dark:bg-gray-900">
        <!-- Panel Header -->
        <div class="mb-4 flex justify-between gap-5">
            <div class="flex flex-col gap-2">
                <p class="text-base font-semibold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.products.edit.images.title') }}
    </p>

                <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                    {{ $t('admin::app.catalog.products.edit.images.info') }}
    </p>
            </div>
        </div>

        <!-- Image Blade Component -->
        <MediaImages name="images[files]" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="images[meta]" allow-multiple="true" show-placeholders="true" enable-seo="true" :uploaded-images="partialScope.product?.images" />
        <template v-for="([metaKey, metaMessages], idx1) in $entries(($str(partialScope.metaKey).startsWith('images.meta.') ? $entries($errors()) : null))" :key="idx1">
    <template v-for="(metaMessage, idx2) in $values(metaMessages)" :key="idx2">
    <p class="mt-1 text-xs italic text-red-600">{{ metaMessage }}</p>
            </template>
    </template></div>
</template>
