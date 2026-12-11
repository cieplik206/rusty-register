<!-- Ported from resources/views/admin/settings/channels/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.channels.edit.title')" />

        <!-- Page Title -->

        <!-- Channel Edit Form -->
        <AdminForm :action="$route('admin.settings.channels.update', { 'id': ($translatable($page.props.channel))?.id, 'locale': ($core.getRequestedLocale())?.code })" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">
            <input type="hidden" name="_method" :value="'PUT'">

            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.channels.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <a
                        :href="$route('admin.settings.channels.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.channels.edit.back-btn') }}
    </a>

                    <button
                        type="submit"
                        class="primary-button"
                        aria-label="Submit"
                    >
                        {{ $t('admin::app.settings.channels.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Locale Switcher -->
            <div class="mt-7 flex items-center justify-between gap-4 max-md:flex-wrap">
                <div class="flex items-center gap-x-1">
                    <Dropdown :position="$cat('bottom-', ($core.getCurrentLocale()?.direction == 'ltr' ? 'left' : 'right'))" :class="($len($core.getAllLocales()) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                            <button
                                type="button"
                                class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                            >
                                <span class="icon-language text-2xl"></span>

                                <span>{{ ($core.getRequestedLocale())?.name }}</span>

                                <span class="icon-sort-down text-2xl"></span>
                            </button>
                        </template><template #content>
                            <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <a
                                    :href="`?${$httpBuildQuery({ 'locale': locale?.code })}`"
                                    :class="`flex gap-2.5 px-5 py-2 text-base cursor-pointer hover:bg-gray-100 dark:hover:bg-gray-950 dark:text-white ${(locale?.code == ($core.getRequestedLocale())?.code ? 'bg-gray-100 dark:bg-gray-950' : '')}`"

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

            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left Component -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General Information -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.channels.edit.general') }}
    </p>

                        <!-- Code -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.edit.code') }}
    </FormLabel>
                            <FormControl type="text" id="code" name="code" rules="required" :value="($old('code') ?? ($translatable($page.props.channel))?.code)" :label="$t('admin::app.settings.channels.edit.code')" :placeholder="$t('admin::app.settings.channels.edit.code')" disabled="disabled" />
                            <input
                                type="hidden"
                                name="code"
                                :value="($translatable($page.props.channel))?.code"
                            />

                            <FormError control-name="code" />
    </FormField>
                        <!-- Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.edit.name') }}
                                <span
                                    class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                >
                                    {{ ($core.getRequestedLocale())?.name }}
                                </span>
                            </FormLabel>
                            <FormControl type="text" :id="$cat(($core.getRequestedLocale())?.code, '[name]')" :name="$cat(($core.getRequestedLocale())?.code, '[name]')" rules="required" :value="($old(($core.getRequestedLocale())?.code)?.['name'] ?? ((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['name'] ?? '') : ''))" :label="$t('admin::app.settings.channels.edit.name')" :placeholder="$t('admin::app.settings.channels.edit.name')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '.name')" />
    </FormField>
                        <!-- Description -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.edit.description') }}
                                <span
                                    class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                >
                                    {{ ($core.getRequestedLocale())?.name }}
                                </span>
                            </FormLabel>
                            <FormControl type="textarea" :id="$cat(($core.getRequestedLocale())?.code, '[description]')" :name="$cat(($core.getRequestedLocale())?.code, '[description]')" :value="($old(($core.getRequestedLocale())?.code)?.['description'] ?? ((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['description'] ?? '') : ''))" :label="$t('admin::app.settings.channels.edit.description')" :placeholder="$t('admin::app.settings.channels.edit.description')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '.description')" />
    </FormField>
                        <!-- Inventory Sources -->
                        <div class="mb-4">
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.edit.inventory-sources') }}
    </FormLabel>
                            <template v-for="(inventorySource, idx1) in $iter($page.props.activeInventorySources)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                    <FormControl type="checkbox" :id="$cat('inventory_sources_', inventorySource?.id)" name="inventory_sources[]" rules="required" :value="inventorySource?.id" :for="$cat('inventory_sources_', inventorySource?.id)" :label="$t('admin::app.settings.channels.edit.inventory-sources')" :checked="$in(inventorySource?.id, ($old('inventory_sources') ?? $list($map(($translatable($page.props.channel))?.inventory_sources, { attribute: 'id' }))))" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        :for="`inventory_sources_${inventorySource?.id}`"

                                    >
                                        {{ inventorySource?.name }}
                                    </label>
                                </FormField>
    </template>
                            <FormError control-name="inventory_sources[]" />
    </div>

                        <!-- Root Category -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.edit.root-category') }}
    </FormLabel>
                            <FormControl type="select" id="root_category_id" name="root_category_id" rules="required" :value="($old('root_category_id') ?? ($translatable($page.props.channel))?.root_category_id)" :label="$t('admin::app.settings.channels.edit.root-category')">
                                <template v-for="(category, idx1) in $iter($page.props.rootCategories)" :key="idx1">
    <option
                                        :value="category?.id"
                                        v-bind="$attrString(($old('root_category_id') == category?.id ? 'selected' : ''))"

                                    >
                                        {{ category?.name }}
                                    </option>
                                </template>
    </FormControl>
                            <FormError control-name="root_category_id" />
    </FormField>
                        <!-- Host Name -->
                        <FormField class="mb-0!">
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.edit.hostname') }}
    </FormLabel>
                            <FormControl type="text" id="hostname" name="hostname" :value="($old('hostname') ?? ($translatable($page.props.channel))?.hostname)" :label="$t('admin::app.settings.channels.edit.hostname')" :placeholder="$t('admin::app.settings.channels.edit.hostname-placeholder')" />
                            <FormError control-name="hostname" />
    </FormField>
    </div>

                    <!-- Logo and Design -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.channels.edit.design') }}
    </p>

                        <!--
                            Themes are switched from Appearance, so that the gallery can warn
                            about the customizations a switch leaves behind. Shown read only
                            here, with the value carried through the form untouched.
                        -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.edit.theme') }}
    </FormLabel>
                            <div class="flex items-center gap-2.5">
                                <p class="text-sm text-gray-800 dark:text-white">
                                    {{ ($config($cat('themes.shop.', ($translatable($page.props.channel))?.theme, '.name')) ?? ((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null)) && (($translatable($page.props.channel))?.theme !== undefined)) && !(($translatable($page.props.channel))?.theme == null) ? ($translatable($page.props.channel))?.theme : '—')) }}
                                </p>

                                <a
                                    :href="$route('admin.appearance.themes.index')"
                                    class="text-sm font-semibold text-blue-600 hover:underline"
                                >
                                    {{ $t('admin::app.appearance.themes.index.title') }}
    </a>
                            </div>

                            <input
                                type="hidden"
                                name="theme"
                                :value="($old('theme') ?? ($translatable($page.props.channel))?.theme)"
                            />

                            <FormError control-name="theme" />
    </FormField>
                        <div class="flex justify-between">
                            <!-- Logo -->
                            <div class="flex w-2/5 flex-col">
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.channels.edit.logo') }}
    </FormLabel>
                                    <MediaImages name="logo" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="logo_meta" enable-seo="true" width="110px" height="110px" :uploaded-images="($truthy(($translatable($page.props.channel))?.logo) ? [{ 'id': 'logo', 'url': ($translatable($page.props.channel))?.logo_url, 'file_name': ($translatable($page.props.channel))?.logo_file_name, 'alt_text': ($translatable($page.props.channel))?.logo_alt }] : [])" />
    </FormField>
                                <p class="text-xs text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.settings.channels.edit.logo-size') }}
    </p>
                            </div>

                            <!-- Favicon -->
                            <div class="flex w-2/5 flex-col">
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.channels.edit.favicon') }}
    </FormLabel>
                                    <MediaImages name="favicon" accepted-types=".bmp,.jpeg,.jpg,.png,.webp,.ico" meta-name="favicon_meta" enable-seo="true" width="110px" height="110px" :uploaded-images="($truthy(($translatable($page.props.channel))?.favicon) ? [{ 'id': 'favicon', 'url': ($translatable($page.props.channel))?.favicon_url, 'file_name': ($translatable($page.props.channel))?.favicon_file_name }] : [])" />
    </FormField>
                                <p class="text-xs text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.settings.channels.edit.favicon-size') }}
    </p>
                            </div>
                        </div>
                    </div>

                    <!-- Home Page SEO -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.channels.edit.seo') }}
    </p>

                        <!-- SEO Title & Description Blade Componnet -->
                        <SeoPreview meta-title-field="meta_title" url-key-field="hostname" meta-description-field="meta_description" url-type="host" />
                        <!-- Meta Title -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.edit.seo-title') }}
                                <span
                                    class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                >
                                    {{ ($core.getRequestedLocale())?.name }}
                                </span>
                            </FormLabel>
                            <FormControl type="text" :name="$cat(($core.getRequestedLocale())?.code, '[seo_title]')" :value="($old(($core.getRequestedLocale())?.code)?.['seo_title'] ?? (((((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : [])) !== undefined) && !((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : [])) == null)) && ((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_title'] !== undefined)) && !((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_title'] == null) ? (((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_title'] : ''))" id="meta_title" rules="required" :label="$t('admin::app.settings.channels.edit.seo-title')" :placeholder="$t('admin::app.settings.channels.edit.seo-title')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '.seo_title')" />
    </FormField>
                        <!-- Meta Keywords -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.edit.seo-keywords') }}
                                <span
                                    class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                >
                                    {{ ($core.getRequestedLocale())?.name }}
                                </span>
                            </FormLabel>
                            <FormControl type="textarea" id="seo_keywords" :name="$cat(($core.getRequestedLocale())?.code, '[seo_keywords]')" :value="($old(($core.getRequestedLocale())?.code)?.['seo_keywords'] ?? (((((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : [])) !== undefined) && !((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : [])) == null)) && ((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_keywords'] !== undefined)) && !((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_keywords'] == null) ? (((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_keywords'] : ''))" :label="$t('admin::app.settings.channels.edit.seo-keywords')" :placeholder="$t('admin::app.settings.channels.edit.seo-keywords')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '.seo_keywords')" />
    </FormField>
                        <!-- Meta Description -->
                        <FormField class="mb-0!">
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.edit.seo-description') }}
                                <span
                                    class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                >
                                    {{ ($core.getRequestedLocale())?.name }}
                                </span>
                            </FormLabel>
                            <FormControl type="textarea" id="meta_description" :name="$cat(($core.getRequestedLocale())?.code, '[seo_description]')" rules="required" :value="($old(($core.getRequestedLocale())?.code)?.['seo_description'] ?? (((((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : [])) !== undefined) && !((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : [])) == null)) && ((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_description'] !== undefined)) && !((((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_description'] == null) ? (((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['home_seo'] ?? []) : []))?.['meta_description'] : ''))" :label="$t('admin::app.settings.channels.edit.seo-description')" :placeholder="$t('admin::app.settings.channels.edit.seo-description')" />
                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '.seo_description')" />
    </FormField>
    </div>

                </div>

                <!-- Right Component -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                    <!-- Currencies and Locale -->
                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.channels.edit.currencies-and-locales') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Locales Checkboxes -->
                            <div class="mb-4">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.channels.edit.locales') }}
    </FormLabel>

                                <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                        <FormControl type="checkbox" :id="$cat('locales_', locale?.id)" name="locales[]" rules="required" :value="locale?.id" :for="$cat('locales_', locale?.id)" :label="$t('admin::app.settings.channels.edit.locales')" :checked="$in(locale?.id, (($old('locales') ?? $list($map(($translatable($page.props.channel))?.locales, { attribute: 'id' })))))" />
                                        <label
                                            class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                            :for="`locales_${locale?.id}`"

                                        >
                                            {{ locale?.name }}
                                        </label>
                                    </FormField>
    </template>
                                <FormError control-name="locales[]" />
    </div>

                            <!-- Default Locale Selector -->
                            <FormField class="mb-4">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.channels.edit.default-locale') }}
    </FormLabel>
                                <FormControl type="select" id="default_locale_id" name="default_locale_id" rules="required" :value="($old('default_locale_id') ?? ($translatable($page.props.channel))?.default_locale_id)" :label="$t('admin::app.settings.channels.edit.default-locale')">
                                    <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <option
                                            :value="locale?.id"

                                        >
                                            {{ locale?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="default_locale_id" />
    </FormField>
                            <!-- Currencies Checkboxes -->
                            <div class="mb-4">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.channels.edit.currencies') }}
    </FormLabel>

                                <template v-for="(currency, idx1) in $values($core.getAllCurrencies())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                        <FormControl type="checkbox" :id="$cat('currencies_', currency?.id)" name="currencies[]" rules="required" :value="currency?.id" :for="$cat('currencies_', currency?.id)" :label="$t('admin::app.settings.channels.edit.currencies')" :checked="$in(currency?.id, (($truthy($old('currencies')) ? $old('currencies') : $list($map(($translatable($page.props.channel))?.currencies, { attribute: 'id' })))))" />
                                        <label
                                            class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                            :for="`currencies_${currency?.id}`"

                                        >
                                            {{ currency?.name }}
                                        </label>
                                    </FormField>
    </template>
                                <FormError control-name="currencies[]" />
    </div>

                            <!-- Default Currency Selector -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.channels.edit.default-currency') }}
    </FormLabel>
                                <FormControl type="select" id="base_currency_id" name="base_currency_id" rules="required" :value="($old('base_currency_id') ?? ($translatable($page.props.channel))?.base_currency_id)" :label="$t('admin::app.settings.channels.edit.default-currency')">
                                    <template v-for="(currency, idx1) in $values($core.getAllCurrencies())" :key="idx1">
    <option
                                            :value="currency?.id"

                                        >
                                            {{ currency?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="base_currency_id" />
    </FormField>
    </template>

                    </Accordion>

                    <!-- Maintenance Mode -->
                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.channels.edit.maintenance-mode') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Maintenance Mode Text -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.channels.edit.maintenance-mode-text') }}
                                    <span
                                        class="rounded-sm border border-gray-200 bg-gray-100 px-1 py-0.5 text-[10px] font-semibold leading-normal text-gray-600"

                                    >
                                        {{ ($core.getRequestedLocale())?.name }}
                                    </span>
                                </FormLabel>
                                <FormControl type="text" id="maintenance-mode-text" :name="$cat(($core.getRequestedLocale())?.code, '[maintenance_mode_text]')" :value="($old(($core.getRequestedLocale())?.code)?.['maintenance_mode_text'] ?? ((($translatable($page.props.channel)) !== undefined) && !(($translatable($page.props.channel)) == null) ? (($translatable($page.props.channel))?.translate?.(($core.getRequestedLocale())?.code)?.['maintenance_mode_text'] ?? '') : ''))" :label="$t('admin::app.settings.channels.edit.maintenance-mode-text')" :placeholder="$t('admin::app.settings.channels.edit.maintenance-mode-text')" />
                                <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '.maintenance_mode_text')" />
    </FormField>
                            <!-- Allowed API's -->
                            <FormField>
                                <FormLabel class="text-gray-800! dark:text-white!">
                                    {{ $t('admin::app.settings.channels.edit.allowed-ips') }}
    </FormLabel>
                                <FormControl type="text" id="allowed-ips" name="allowed_ips" :value="($old('allowed_ips') ?? ($translatable($page.props.channel))?.allowed_ips)" :label="$t('admin::app.settings.channels.edit.allowed-ips')" :placeholder="$t('admin::app.settings.channels.edit.allowed-ips')" />
                                <FormError control-name="allowed_ips" />
    </FormField>
                            <!-- Maintenance Mode Switcher -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.settings.channels.edit.status') }}
    </FormLabel>
                                <FormControl type="switch" name="is_maintenance_on" :value="1" :label="$t('admin::app.settings.channels.edit.status')" :checked="$truthy(($translatable($page.props.channel))?.is_maintenance_on)" />
                                <FormError control-name="is_maintenance_on" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
