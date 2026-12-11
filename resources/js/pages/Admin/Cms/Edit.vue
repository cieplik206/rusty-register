<!-- Ported from resources/views/admin/cms/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.cms.edit.title')" />

        <AdminForm :action="$route('admin.cms.update', ($translatable($page.props.page))?.id)" method="PUT" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.cms.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.cms.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.cms.edit.back-btn') }}
    </a>

                    <a class="secondary-button" :href="$route('admin.cms.versions', ($translatable($page.props.page))?.id) + '?locale=' + encodeURIComponent($core.getRequestedLocale()?.code || '')">{{ $t('admin::app.cms.versions.title') }}</a>
                    <!-- Preview Button -->
                    <template v-if="$truthy(($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code))">
    <a
                            :href="$route('shop.cms.page', ($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['url_key'])"
                            class="secondary-button"
                            target="_blank"
                        >
                            {{ $t('admin::app.cms.edit.preview-btn') }}
    </a>
                    </template>
                    <!--Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.cms.edit.save-btn') }}
    </button>
                </div>
            </div>

            <div class="mt-7 flex items-center justify-between gap-4 max-md:flex-wrap">
                <div class="flex items-center gap-x-1">
                    <!-- Locale Switcher -->
                    <Dropdown :position="$cat('bottom-', ($core.getCurrentLocale()?.direction == 'ltr' ? 'left' : 'right'))" :class="($len($core.getAllLocales()) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                            <button
                                type="button"
                                class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                            >
                                <span class="icon-language text-2xl"></span>

                                <span>{{ ($core.getRequestedLocale())?.name }}</span>

                                <input
                                    type="hidden"
                                    name="locale"
                                    :value="($core.getRequestedLocale())?.code"
                                />

                                <span class="icon-sort-down text-2xl"></span>
                            </button>
                        </template><template #content>
                            <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <a
                                    :href="`?${$httpBuildQuery({ 'locale': locale?.code })}`"
                                    :class="`flex gap-2.5 px-5 py-2 text-base  cursor-pointer hover:bg-gray-100 dark:hover:bg-gray-950 dark:text-white ${(locale?.code == ($core.getRequestedLocale())?.code ? 'bg-gray-100 dark:bg-gray-950' : '')}`"

                                >
                                    {{ locale?.name }}
                                </a>
                            </template>
    </template>
                        <!-- Dropdown Toggler -->

                        <!-- Dropdown Content -->

                    </Dropdown>
    </div>
            </div>

              <!-- body content -->
              <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left sub-component -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!--Content -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.cms.edit.description') }}
    </p>

                        <FormField class="mb-0!">
                            <FormLabel class="required">
                                {{ $t('admin::app.cms.edit.content') }}
    </FormLabel>
                            <FormControl type="textarea" id="content" :name="$cat(($core.getRequestedLocale())?.code, '[html_content]')" rules="required" :value="($old(($core.getRequestedLocale())?.code)?.['html_content'] ?? ((($translatable($page.props.page)) !== undefined) && !(($translatable($page.props.page)) == null) ? (($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['html_content'] ?? '') : ''))" :label="$t('admin::app.cms.edit.content')" :placeholder="$t('admin::app.cms.edit.content')" :tinymce="true" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[html_content]')" />
    </FormField>
    </div>

                    <!-- SEO Input Fields -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.cms.edit.seo') }}
    </p>

                        <!-- SEO Title & Description Blade Component -->
                        <SeoPreview slug="page" meta-title-field="meta_title" url-key-field="url_key" meta-description-field="meta_description" />
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.cms.edit.meta-title') }}
    </FormLabel>
                            <FormControl type="text" id="meta_title" :name="$cat(($core.getRequestedLocale())?.code, '[meta_title]')" :value="($old(($core.getRequestedLocale())?.code)?.['meta_title'] ?? ((($translatable($page.props.page)) !== undefined) && !(($translatable($page.props.page)) == null) ? (($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['meta_title'] ?? '') : ''))" :label="$t('admin::app.cms.edit.meta-title')" :placeholder="$t('admin::app.cms.edit.meta-title')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[meta_title]')" />
    </FormField>
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.cms.edit.url-key') }}
    </FormLabel>
                            <FormControl type="text" id="url_key" :name="$cat(($core.getRequestedLocale())?.code, '[url_key]')" rules="required" :value="($old(($core.getRequestedLocale())?.code)?.['url_key'] ?? ((($translatable($page.props.page)) !== undefined) && !(($translatable($page.props.page)) == null) ? (($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['url_key'] ?? '') : ''))" :label="$t('admin::app.cms.edit.url-key')" :placeholder="$t('admin::app.cms.edit.url-key')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[url_key]')" />
    </FormField>
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.cms.edit.meta-keywords') }}
    </FormLabel>
                            <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="meta_keywords" :name="$cat(($core.getRequestedLocale())?.code, '[meta_keywords]')" :value="($old(($core.getRequestedLocale())?.code)?.['meta_keywords'] ?? ((($translatable($page.props.page)) !== undefined) && !(($translatable($page.props.page)) == null) ? (($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['meta_keywords'] ?? '') : ''))" :label="$t('admin::app.cms.edit.meta-keywords')" :placeholder="$t('admin::app.cms.edit.meta-keywords')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[meta_keywords]')" />
    </FormField>
                        <FormField class="mb-0!">
                            <FormLabel>
                                {{ $t('admin::app.cms.edit.meta-description') }}
    </FormLabel>
                            <FormControl type="textarea" class="text-gray-600 dark:text-gray-300" id="meta_description" :name="$cat(($core.getRequestedLocale())?.code, '[meta_description]')" :value="($old(($core.getRequestedLocale())?.code)?.['meta_description'] ?? ((($translatable($page.props.page)) !== undefined) && !(($translatable($page.props.page)) == null) ? (($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['meta_description'] ?? '') : ''))" :label="$t('admin::app.cms.edit.meta-description')" :placeholder="$t('admin::app.cms.edit.meta-description')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[meta_description]')" />
    </FormField>
    </div>

                </div>

                <!-- Right sub-component -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">
                    <!-- General -->

                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.cms.create.general') }}
    </p>
                            </div>
                        </template><template #content>
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.cms.edit.page-title') }}
    </FormLabel>
                                <FormControl type="text" :id="$cat(($core.getRequestedLocale())?.code, '[page_title]')" :name="$cat(($core.getRequestedLocale())?.code, '[page_title]')" rules="required" :value="($old(($core.getRequestedLocale())?.code)?.['page_title'] ?? ((($translatable($page.props.page)) !== undefined) && !(($translatable($page.props.page)) == null) ? (($translatable($page.props.page))?.translate?.(($core.getRequestedLocale())?.code)?.['page_title'] ?? '') : ''))" :label="$t('admin::app.cms.edit.page-title')" :placeholder="$t('admin::app.cms.edit.page-title')" />
                                <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[page_title]')" />
    </FormField>
                            <!-- Select Channels -->
                            <FormLabel class="required">
                                {{ $t('admin::app.cms.create.channels') }}
    </FormLabel>
                            <template v-for="(channel, idx1) in $values($core.getAllChannels())" :key="idx1">
    <FormField class="mb-2! flex select-none items-center gap-2.5 last:mb-0!">
                                    <FormControl type="checkbox" :id="$cat('channels_', channel?.id)" name="channels[]" rules="required" :value="channel?.id" :for="$cat('channels_', channel?.id)" :label="$t('admin::app.cms.create.channels')" :checked="$in(channel?.id, (($old('inventory_sources') ?? $list($map(($translatable($page.props.page))?.channels, { attribute: 'id' })))))" />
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
