<!-- Ported from resources/views/admin/settings/data-transfer/imports/images.html -->
<script setup lang="ts">
import { computed } from 'vue'
import { usePage } from '@inertiajs/vue3'
import { useFormValues } from 'vee-validate'

// The includer's locals (a loop's item, `with` names) over the page's props.
const props = defineProps<{ scope?: Record<string, any> }>()
const page = usePage()
const partialScope = computed<Record<string, any>>(() => ({ ...page.props, ...(props.scope ?? {}) }))

const formValues = useFormValues()
import './Partial.view.js'
</script>

<template>
    <!-- Product Images Panel -->
    <div
        class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900"
        id="import-images-panel"
        :data-image-types="JSON.stringify(partialScope.imageTypes)"
    >
        <p class="text-base font-semibold text-gray-800 dark:text-white">
            {{ $t('admin::app.settings.data-transfer.imports.images.title') }}
    </p>

        <p class="mb-4 mt-1 text-xs text-gray-600 dark:text-gray-300">
            {{ $t('admin::app.settings.data-transfer.imports.images.info') }}
    </p>

        <div class="grid gap-2.5">
            <!-- Each method is one label holding a screen-reader-only radio, so the whole card is clickable while the control stays keyboard reachable. The radio's siblings react to it with `peer-checked:` and the card itself with `has-checked:` — which is why the dot, the text and the revealed field are all direct children of the label rather than nested: `peer-checked:` only reaches siblings. -->

            <!-- Method: links in the file -->
            <label class="relative grid cursor-pointer gap-1 rounded-sm border border-gray-300 p-4 transition-all ltr:pl-12 rtl:pr-12 hover:border-gray-400 has-checked:border-blue-600 has-checked:bg-blue-50 dark:border-gray-700 dark:hover:border-gray-600 dark:has-checked:border-blue-400 dark:has-checked:bg-gray-800">
                <input
                    type="radio"
                    name="image_source"
                    value="url"
                    class="peer sr-only"
                     :checked="(($old('image_source', (((partialScope.import !== undefined) && !(partialScope.import == null)) && !(partialScope.import?.image_source == null) ? partialScope.import?.image_source : 'directory'))) == 'url' ? true : undefined)"             />

                <span class="icon-radio-normal absolute top-4 text-2xl text-gray-500 peer-checked:icon-radio-selected peer-checked:text-blue-600 ltr:left-4 rtl:right-4 dark:text-gray-400"></span>

                <span class="flex flex-wrap items-center gap-2">
                    <span class="font-medium text-gray-800 dark:text-white">
                        {{ $t('admin::app.settings.data-transfer.imports.images.url-title') }}
    </span>

                    <span class="label-active">
                        {{ $t('admin::app.settings.data-transfer.imports.images.recommended') }}
    </span>
                </span>

                <span class="text-xs text-gray-600 dark:text-gray-300">
                    {{ $t('admin::app.settings.data-transfer.imports.images.url-info') }}
    </span>
            </label>

            <!-- Method: upload an archive -->
            <label class="relative grid cursor-pointer gap-1 rounded-sm border border-gray-300 p-4 transition-all ltr:pl-12 rtl:pr-12 hover:border-gray-400 has-checked:border-blue-600 has-checked:bg-blue-50 dark:border-gray-700 dark:hover:border-gray-600 dark:has-checked:border-blue-400 dark:has-checked:bg-gray-800">
                <input
                    type="radio"
                    name="image_source"
                    value="upload"
                    class="peer sr-only"
                     :checked="(($old('image_source', (((partialScope.import !== undefined) && !(partialScope.import == null)) && !(partialScope.import?.image_source == null) ? partialScope.import?.image_source : 'directory'))) == 'upload' ? true : undefined)"             />

                <span class="icon-radio-normal absolute top-4 text-2xl text-gray-500 peer-checked:icon-radio-selected peer-checked:text-blue-600 ltr:left-4 rtl:right-4 dark:text-gray-400"></span>

                <span class="font-medium text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.data-transfer.imports.images.upload-title') }}
    </span>

                <span class="text-xs text-gray-600 dark:text-gray-300">
                    {{ $t('admin::app.settings.data-transfer.imports.images.upload-info') }}
    </span>

                <span class="mt-2 hidden peer-checked:block">
                    <FormField class="mb-0!">
                        <FormControl type="file" name="upload_images" accept=".zip" :label="$t('admin::app.settings.data-transfer.imports.images.upload-title')" />
                        <!-- The sample archive holds exactly the files the sample sheet names, so the two can be downloaded and uploaded together to see the method work end to end. -->
                        <template v-if="$truthy(partialScope.hasSampleImagesZip)">
    <a
                                :href="`${$route('admin.settings.data_transfer.imports.download_sample_zip', { 'type': ':type:' })}`.replace(':type:', formValues.type)"
                                target="_blank"
                                class="mt-2 inline-block cursor-pointer text-sm text-blue-600 transition-all hover:underline"
                            >
                                {{ $t('admin::app.settings.data-transfer.imports.images.download-sample-zip') }}
    </a>
                        </template>
                        <!-- An empty file field reads as "no images uploaded", so an import that already has some says so — otherwise editing anything else on the form looks like it lost them. -->
                        <template v-if="$truthy((((partialScope.uploadedImagesCount !== undefined) && !(partialScope.uploadedImagesCount == null) ? partialScope.uploadedImagesCount : 0)))">
    <p class="mt-2 text-xs text-gray-600 dark:text-gray-300">
                                <template v-if="$truthy((((((partialScope.import !== undefined) && !(partialScope.import == null)) && (partialScope.import?.images_archive_name !== undefined)) && !(partialScope.import?.images_archive_name == null) ? partialScope.import?.images_archive_name : null)))">                                {{ $t('admin::app.settings.data-transfer.imports.images.current-archive', { 'name': (((((partialScope.import !== undefined) && !(partialScope.import == null)) && (partialScope.import?.images_archive_name !== undefined)) && !(partialScope.import?.images_archive_name == null) ? partialScope.import?.images_archive_name : null)), 'count': (((partialScope.uploadedImagesCount !== undefined) && !(partialScope.uploadedImagesCount == null) ? partialScope.uploadedImagesCount : 0)) }) }}
    </template><template v-else>                                {{ $t('admin::app.settings.data-transfer.imports.images.current-images', { 'count': (((partialScope.uploadedImagesCount !== undefined) && !(partialScope.uploadedImagesCount == null) ? partialScope.uploadedImagesCount : 0)) }) }}
    </template>
    </p>

                            <p class="mt-1 text-xs text-gray-600 dark:text-gray-300">
                                {{ $t('admin::app.settings.data-transfer.imports.images.replace-archive') }}
    </p>
                        </template>
                        <FormError control-name="upload_images" />
    </FormField>
    </span>
            </label>

            <!-- Method: a directory placed on the server -->
            <label class="relative grid cursor-pointer gap-1 rounded-sm border border-gray-300 p-4 transition-all ltr:pl-12 rtl:pr-12 hover:border-gray-400 has-checked:border-blue-600 has-checked:bg-blue-50 dark:border-gray-700 dark:hover:border-gray-600 dark:has-checked:border-blue-400 dark:has-checked:bg-gray-800">
                <input
                    type="radio"
                    name="image_source"
                    value="directory"
                    class="peer sr-only"
                     :checked="(($old('image_source', (((partialScope.import !== undefined) && !(partialScope.import == null)) && !(partialScope.import?.image_source == null) ? partialScope.import?.image_source : 'directory'))) == 'directory' ? true : undefined)"             />

                <span class="icon-radio-normal absolute top-4 text-2xl text-gray-500 peer-checked:icon-radio-selected peer-checked:text-blue-600 ltr:left-4 rtl:right-4 dark:text-gray-400"></span>

                <span class="font-medium text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.data-transfer.imports.images.directory-title') }}
    </span>

                <span class="text-xs text-gray-600 dark:text-gray-300">
                    {{ $t('admin::app.settings.data-transfer.imports.images.directory-info') }}
    </span>

                <span class="mt-2 hidden peer-checked:block">
                    <FormField class="mb-0!">
                        <FormControl type="text" name="images_directory_path" :value="($old('images_directory_path') ?? ((((partialScope.import !== undefined) && !(partialScope.import == null)) && (partialScope.import?.images_directory_path !== undefined)) && !(partialScope.import?.images_directory_path == null) ? partialScope.import?.images_directory_path : ''))" :placeholder="$t('admin::app.settings.data-transfer.imports.images.directory-placeholder')" />
                        <p class="mt-2 text-xs text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.settings.data-transfer.imports.images.directory-hint') }}
    </p>

                        <p class="mt-2 text-xs text-gray-600 dark:text-gray-300">
                            {{ $t('admin::app.settings.data-transfer.imports.images.directory-example') }}
    </p>

                        <FormError control-name="images_directory_path" />
    </FormField>
    </span>
            </label>
        </div>
    </div>
</template>
