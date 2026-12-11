<!-- Ported from resources/views/admin/settings/channels/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
</script>

<template>
    <Head :title="$t('admin::app.settings.channels.create.title')" />

        <!-- Page Title -->

        <AdminForm :action="$route('admin.settings.channels.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.settings.channels.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.settings.channels.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.settings.channels.create.cancel') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.settings.channels.create.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Body Content -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left sub-component -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General Information -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.channels.create.general') }}
    </p>

                        <!-- Code -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.code') }}
    </FormLabel>
                            <FormControl type="text" id="code" name="code" rules="required" :value="$old('code')" :label="$t('admin::app.settings.channels.create.code')" :placeholder="$t('admin::app.settings.channels.create.code')" />
                            <FormError control-name="code" />
    </FormField>
                        <!-- Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.name') }}
    </FormLabel>
                            <FormControl type="text" id="name" name="name" rules="required" :value="$old('name')" :label="$t('admin::app.settings.channels.create.name')" :placeholder="$t('admin::app.settings.channels.create.name')" />
                            <FormError control-name="name" />
    </FormField>
                        <!-- Description -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.create.description') }}
    </FormLabel>
                            <FormControl type="textarea" id="description" name="description" :value="$old('description')" :label="$t('admin::app.settings.channels.create.description')" :placeholder="$t('admin::app.settings.channels.create.description')" />
                            <FormError control-name="description" />
    </FormField>
                        <!-- Inventory Sources -->
                        <div class="mb-4">
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.inventory-sources') }}
    </FormLabel>
                            <template v-for="(inventorySource, idx1) in $iter($page.props.activeInventorySources)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                    <FormControl type="checkbox" :id="$cat('inventory_sources_', inventorySource?.id)" name="inventory_sources[]" rules="required" :value="inventorySource?.id" :for="$cat('inventory_sources_', inventorySource?.id)" :label="$t('admin::app.settings.channels.create.inventory-sources')" />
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
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.root-category') }}
    </FormLabel>
                            <FormControl type="select" id="root_category_id" name="root_category_id" rules="required" :value="$old('root_category_id')" :label="$t('admin::app.settings.channels.create.root-category')">
                                <!-- Default Option -->
                                <option value="">
                                    {{ $t('admin::app.settings.channels.create.select-root-category') }}
    </option>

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
                                {{ $t('admin::app.settings.channels.create.hostname') }}
    </FormLabel>
                            <FormControl type="text" id="hostname" name="hostname" :value="$old('hostname')" :label="$t('admin::app.settings.channels.create.hostname')" :placeholder="$t('admin::app.settings.channels.create.hostname-placeholder')" />
                            <FormError control-name="hostname" />
    </FormField>
    </div>

                    <!-- Logo and Design -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.channels.create.design') }}
    </p>

                        <!-- Theme Selector -->
                        <FormField>
                            <FormLabel>
                                {{ $t('admin::app.settings.channels.create.theme') }}
    </FormLabel>
                            <FormControl type="select" id="theme" name="theme" :value="$config('themes.admin-default')" :label="$t('admin::app.settings.channels.create.theme')">
                                <template v-for="([themeCode, theme], idx1) in $entries($config('themes.shop'))" :key="idx1">
    <option
                                        :value="themeCode"
                                        v-bind="$attrString(($old('theme') == themeCode ? 'selected' : ''))"

                                    >
                                        {{ theme?.['name'] }}
                                    </option>
                                </template>
    </FormControl>
                            <FormError control-name="theme" />
    </FormField>
                        <div class="flex justify-between">
                            <!-- Logo -->
                            <div class="flex w-2/5 flex-col">
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.channels.create.logo') }}
    </FormLabel>
                                    <MediaImages name="logo" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="logo_meta" enable-seo="true" width="110px" height="110px" />
    </FormField>
                                <p class="text-xs text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.settings.channels.create.logo-size') }}
    </p>
                            </div>

                            <!-- Favicon -->
                            <div class="flex w-2/5 flex-col">
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.channels.create.favicon') }}
    </FormLabel>
                                    <MediaImages name="favicon" accepted-types=".bmp,.jpeg,.jpg,.png,.webp,.ico" meta-name="favicon_meta" enable-seo="true" width="110px" height="110px" />
    </FormField>
                                <p class="text-xs text-gray-600 dark:text-gray-300">
                                    {{ $t('admin::app.settings.channels.create.favicon-size') }}
    </p>
                            </div>
                        </div>
                    </div>

                    <!-- Home Page SEO -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.settings.channels.create.seo') }}
    </p>

                        <!-- SEO Title & Description Blade Component -->
                        <SeoPreview meta-title-field="meta_title" url-key-field="hostname" meta-description-field="meta_description" url-type="host" />
                        <!-- SEO Title -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.seo-title') }}
    </FormLabel>
                            <FormControl type="text" id="meta_title" name="seo_title" rules="required" :value="$old('seo_title')" :label="$t('admin::app.settings.channels.create.seo-title')" :placeholder="$t('admin::app.settings.channels.create.seo-title')" />
                            <FormError control-name="seo_title" />
    </FormField>
                        <!-- SEO Keywords -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.seo-keywords') }}
    </FormLabel>
                            <FormControl type="textarea" id="seo_keywords" name="seo_keywords" rules="required" :value="$old('seo_keywords')" :label="$t('admin::app.settings.channels.create.seo-keywords')" :placeholder="$t('admin::app.settings.channels.create.seo-keywords')" />
                            <FormError control-name="seo_keywords" />
    </FormField>
                        <!-- SEO Description -->
                        <FormField class="mb-0!">
                            <FormLabel class="required">
                                {{ $t('admin::app.settings.channels.create.seo-description') }}
    </FormLabel>
                            <FormControl type="textarea" id="meta_description" name="seo_description" rules="required" :value="$old('seo_description')" :label="$t('admin::app.settings.channels.create.seo-description')" :placeholder="$t('admin::app.settings.channels.create.seo-description')" />
                            <FormError control-name="seo_description" />
    </FormField>
    </div>

                </div>

                <!-- Right sub-component -->
                <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                    <!-- Currencies and Locales -->
                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.settings.channels.create.currencies-and-locales') }}
    </p>
                        </template><template #content>
                            <!-- Locale Checkboxes  -->
                            <div class="mb-4">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.channels.create.locales') }}
    </FormLabel>
                                <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                        <FormControl type="checkbox" :id="$cat('locales_', locale?.id)" name="locales[]" rules="required" :value="locale?.id" :for="$cat('locales_', locale?.id)" :label="$t('admin::app.settings.channels.create.locales')" />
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
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.channels.create.default-locale') }}
    </FormLabel>
                                <FormControl type="select" id="default_locale_id" name="default_locale_id" rules="required" :value="$old('default_locale_id')" :label="$t('admin::app.settings.channels.create.default-locale')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.settings.channels.create.select-default-locale') }}
    </option>

                                    <template v-for="(locale, idx1) in $values($core.getAllLocales())" :key="idx1">
    <option
                                            :value="locale?.id"
                                            v-bind="$attrString(($old('default_locale_id') == locale?.id ? 'selected' : ''))"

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
                                    {{ $t('admin::app.settings.channels.create.currencies') }}
    </FormLabel>
                                <template v-for="(currency, idx1) in $values($core.getAllCurrencies())" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5">
                                        <FormControl type="checkbox" :id="$cat('currencies_', currency?.id)" name="currencies[]" rules="required" :value="currency?.id" :for="$cat('currencies_', currency?.id)" :label="$t('admin::app.settings.channels.create.currencies')" />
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
                                    {{ $t('admin::app.settings.channels.create.default-currency') }}
    </FormLabel>
                                <FormControl type="select" id="base_currency_id" name="base_currency_id" rules="required" :value="$old('base_currency_id')" :label="$t('admin::app.settings.channels.create.default-currency')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.settings.channels.create.select-default-currency') }}
    </option>

                                    <template v-for="(currency, idx1) in $values($core.getAllCurrencies())" :key="idx1">
    <option
                                            :value="currency?.id"
                                            v-bind="$attrString(($old('base_currency_id') == currency?.id ? 'selected' : ''))"

                                        >
                                            {{ currency?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="base_currency_id" />
    </FormField>
    </template>

                    </Accordion>

                    <!-- settings -->
                    <Accordion><template #header>
                            <div class="flex items-center justify-between">
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.channels.create.settings') }}
    </p>
                            </div>
                        </template><template #content>
                            <!-- Maintenance Mode Text  -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.settings.channels.create.maintenance-mode-text') }}
    </FormLabel>
                                <FormControl type="text" id="maintenance-mode-text" name="maintenance_mode_text" :value="$old('maintenance_mode_text')" :label="$t('admin::app.settings.channels.create.maintenance-mode-text')" :placeholder="$t('admin::app.settings.channels.create.maintenance-mode-text')" />
                                <FormError control-name="maintenance_mode_text" />
    </FormField>
                            <!-- Allowed API's  -->
                            <FormField>
                                <FormLabel class="text-gray-800! dark:text-white!">
                                    {{ $t('admin::app.settings.channels.create.allowed-ips') }}
    </FormLabel>
                                <FormControl type="text" id="allowed-ips" name="allowed_ips" :value="$old('allowed_ips')" :label="$t('admin::app.settings.channels.create.allowed-ips')" :placeholder="$t('admin::app.settings.channels.create.allowed-ips')" />
                                <FormError control-name="allowed_ips" />
    </FormField>
                            <!-- Maintenance Mode Switcher -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.settings.channels.create.status') }}
    </FormLabel>
    <FormControl type="switch" id="maintenance-mode-status" name="is_maintenance_on" :value="1" :checked="false" />
                                <FormError control-name="is_maintenance_on" />
    </FormField>
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
