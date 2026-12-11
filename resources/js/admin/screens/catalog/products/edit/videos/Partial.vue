<!-- hand-maintained, ported from resources/views/admin/catalog/products/edit/videos.html -->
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
                    {{ $t('admin::app.catalog.products.edit.videos.title') }}
    </p>

                <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                    {{ $t('admin::app.catalog.products.edit.videos.info', { 'size': $cat(partialScope.productVideoMaxSize, ' KB') }) }}
    </p>
            </div>
        </div>

        <!-- Video Blade Component -->
        <MediaVideos name="videos[files]" meta-name="videos[meta]" :allow-multiple="true" :enable-seo="true" :uploaded-videos="partialScope.product?.videos" :accepted-types="partialScope.productVideoAcceptedTypes" :max-size="partialScope.productVideoMaxSize" /></div>
</template>
