<!-- Ported from resources/views/admin/cms/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.cms.create.title')" />

        <!--Page title -->

        <!--Create Page Form -->
        <AdminForm :action="$route('admin.cms.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.cms.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.cms.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.account.edit.back-btn') }}
    </a>

                    <!--Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.cms.create.save-btn') }}
    </button>
                </div>
            </div>

            <!-- body content -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left sub-component -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!--Content -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.cms.create.description') }}
    </p>

                        <!-- Html Content -->
                        <FormField class="mb-0!">
                            <FormLabel class="required">
                                {{ $t('admin::app.cms.create.content') }}
    </FormLabel>
                            <FormControl type="textarea" id="content" name="html_content" rules="required" :value="$old('html_content')" :label="$t('admin::app.cms.create.content')" :placeholder="$t('admin::app.cms.create.content')" :tinymce="true" />
                            <FormError control-name="html_content" />
    </FormField>
    </div>

                    <!-- SEO Input Fields -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.cms.create.seo') }}
    </p>

                        <!-- SEO Title & Description Blade Component -->
                        <SeoPreview slug="page" meta-title-field="meta_title" url-key-field="url_key" meta-description-field="meta_description" />
                        <!-- Meta Title -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.cms.create.meta-title') }}
    </FormLabel>
                            <FormControl type="text" id="meta_title" name="meta_title" :value="$old('meta_title')" :label="$t('admin::app.cms.create.meta-title')" :placeholder="$t('admin::app.cms.create.meta-title')" />
                            <FormError control-name="meta_title" />
    </FormField>
                        <!-- URL Key -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.cms.create.url-key') }}
    </FormLabel>
                            <FormControl type="text" id="url_key" name="url_key" rules="required" :value="$old('url_key')" :label="$t('admin::app.cms.create.url-key')" :placeholder="$t('admin::app.cms.create.url-key')" />
                            <FormError control-name="url_key" />
    </FormField>
                        <!-- Meta Keywords -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.cms.create.meta-keywords') }}
    </FormLabel>
                            <FormControl type="textarea" id="meta_keywords" name="meta_keywords" :value="$old('meta_keywords')" :label="$t('admin::app.cms.create.meta-keywords')" :placeholder="$t('admin::app.cms.create.meta-keywords')" />
                            <FormError control-name="meta_keywords" />
    </FormField>
                        <!-- Meta Description -->
                        <FormField class="mb-0!">
                            <FormLabel>
                                {{ $t('admin::app.cms.create.meta-description') }}
    </FormLabel>
                            <FormControl type="textarea" id="meta_description" name="meta_description" :value="$old('meta_description')" :label="$t('admin::app.cms.create.meta-description')" :placeholder="$t('admin::app.cms.create.meta-description')" />
                            <FormError control-name="meta_description" />
    </FormField>
    </div>

                </div>

                <!-- Right sub-component -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                    <!-- General -->

                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.cms.create.general') }}
    </p>
                        </template><template #content>
                            <!-- Page Title -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.cms.create.page-title') }}
    </FormLabel>
                                <FormControl type="text" id="page_title" name="page_title" rules="required" :value="$old('page_title')" :label="$t('admin::app.cms.create.page-title')" :placeholder="$t('admin::app.cms.create.page-title')" />
                                <FormError control-name="page_title" />
    </FormField>
                            <!-- Select Channels -->
                            <FormLabel class="required">
                                {{ $t('admin::app.cms.create.channels') }}
    </FormLabel>
                            <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex select-none items-center gap-2.5 last:mb-0!">
                                    <FormControl type="checkbox" :id="$cat('channels_', channel?.id)" name="channels[]" rules="required" :value="channel?.id" :for="$cat('channels_', channel?.id)" :label="$t('admin::app.cms.create.channels')" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        :for="`channels_${channel?.id}`"

                                    >
                                        {{ $core.getChannelName(channel) }}
                                    </label>
                                </FormField>
    </template>
                            <FormError control-name="channels[]" />
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
