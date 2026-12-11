<!--
    `admin::media.images`: image upload with previews, reordering, replacing and removal (and,
    with Magic AI on, generation). Uploaded images are `{ id, url }`.
-->
<script setup lang="ts">
import { computed, inject } from 'vue'

import { $values } from '../../runtime'
import VMediaImages from '../internal/media/images/VMediaImages.vue'

const props = withDefaults(
    defineProps<{
        name?: string
        allowMultiple?: boolean
        showPlaceholders?: boolean
        uploadedImages?: unknown
        width?: string
        height?: string
        enableSeo?: boolean
        metaName?: string
        acceptedTypes?: string
        maxSize?: number | string
    }>(),
    {
        name: 'images',
        allowMultiple: false,
        showPlaceholders: false,
        uploadedImages: () => [],
        width: '120px',
        height: '120px',
        enableSeo: false,
        metaName: '',
        acceptedTypes: 'image/*',
        maxSize: 0,
    },
)

/** The enclosing form's errors and `setFieldError`, which the Blade component read from the form's slot. */
const form = inject<{ errors?: Record<string, any>; setFieldError?: Function }>('adminFormSlot', {})
const images = computed(() => $values(props.uploadedImages))
</script>

<template>
    <VMediaImages
        :name="name"
        :allow-multiple="allowMultiple"
        :show-placeholders="showPlaceholders"
        :enable-seo="enableSeo"
        :meta-name="metaName"
        :accepted-types="acceptedTypes"
        :max-size="Number(maxSize) || 0"
        :uploaded-images="images"
        :width="width"
        :height="height"
        :errors="form.errors"
        :set-field-error="form.setFieldError"
    />
</template>
