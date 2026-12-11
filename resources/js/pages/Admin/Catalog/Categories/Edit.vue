<!-- Ported from resources/views/admin/catalog/categories/edit.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VDescription from '../../../../admin/screens/catalog/categories/edit/VDescription.vue'
</script>

<template>
    <Head :title="$t('admin::app.catalog.categories.edit.title')" />

        <!-- Category Edit Form -->
        <AdminForm :action="$route('admin.catalog.categories.update', ($translatable($page.props.category))?.id)" enctype="multipart/form-data" method="PUT" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.categories.edit.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.catalog.categories.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.catalog.categories.edit.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.catalog.categories.edit.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Filter Row -->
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

            <!-- Full Pannel -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                <!-- Left Section -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.categories.edit.general') }}
    </p>

                        <!-- Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.catalog.categories.edit.name') }}
    </FormLabel>
                            <v-field
                                type="text"
                                :name="`${($core.getRequestedLocale())?.code}[name]`"
                                :value="($old(($core.getRequestedLocale())?.code)?.['name'] ?? ((($translatable($page.props.category)) !== undefined) && !(($translatable($page.props.category)) == null) ? (($translatable($page.props.category))?.translate?.(($core.getRequestedLocale())?.code)?.['name'] ?? '') : ''))"
                                :label="$t('admin::app.catalog.categories.edit.name')"
                                rules="required"
                                v-slot="{ field }"
                            >
                                <input
                                    type="text"
                                    :name="`${($core.getRequestedLocale())?.code}[name]`"
                                    :id="`${($core.getRequestedLocale())?.code}[name]`"
                                    v-bind="field"
                                    :class="[errors[`${($core.getRequestedLocale())?.code}[name]`] ? 'border border-red-600 hover:border-red-600' : '']"
                                    class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                    :placeholder="$t('admin::app.catalog.categories.edit.name')"
                                    v-slugify-target="{ target: $cat(($core.getRequestedLocale())?.code, '[slug]'), set: setValues }"
                                />
                            </v-field>

                            <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[name]')" />
    </FormField>
                        <template v-if="$truthy($len($page.props.categories))">
    <div>
                                <!-- Parent category -->
                                <label class="mb-2.5 block text-xs font-medium leading-6 text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.edit.select-parent-category') }}
    </label>

                                <!-- Radio select button -->
                                <div class="flex flex-col gap-3">
                                    <TreeView input-type="radio" name-field="parent_id" value-field="id" id-field="id" :items="JSON.stringify($page.props.categories)" :value="JSON.stringify(($translatable($page.props.category))?.parent_id)" :fallback-locale="$config('app.fallback_locale')" />
    </div>
                            </div>
                        </template>
    </div>

                    <!-- Description and images -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.categories.edit.description-and-images') }}
    </p>

                        <!-- Description -->
                        <v-description v-slot="{ isDescriptionRequired }">
                            <FormField>
                                <FormLabel :class="{ 'required' : isDescriptionRequired}">
                                    {{ $t('admin::app.catalog.categories.edit.description') }}
    </FormLabel>
                                <FormControl type="textarea" id="description" class="description" :name="$cat(($core.getRequestedLocale())?.code, '[description]')" :rules="{ 'required' : isDescriptionRequired}" :value="($old(($core.getRequestedLocale())?.code)?.['description'] ?? ((($translatable($page.props.category)) !== undefined) && !(($translatable($page.props.category)) == null) ? (($translatable($page.props.category))?.translate?.(($core.getRequestedLocale())?.code)?.['description'] ?? '') : ''))" :label="$t('admin::app.catalog.categories.edit.description')" :tinymce="true" />
                                <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[description]')" />
    </FormField>
    </v-description>

                        <div class="flex pt-5">
                            <!-- Add Logo -->
                            <div class="flex w-2/5 flex-col gap-2">
                                <p class="font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.edit.logo') }}
    </p>

                                <p class="text-xs text-gray-500">
                                    {{ $t('admin::app.catalog.categories.edit.logo-size') }}
    </p>

                                <MediaImages name="logo_path" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="logo_meta" enable-seo="true" :uploaded-images="($truthy(($translatable($page.props.category))?.logo_path) ? [{ 'id': 'logo_path', 'url': ($translatable($page.props.category))?.logo_url, 'file_name': ($translatable($page.props.category))?.logo_file_name, 'alt_text': ($translatable($page.props.category))?.logo_alt }] : [])" />
    </div>

                            <!-- Add Banner -->
                            <div class="flex w-3/5 flex-col gap-2">
                                <p class="font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.edit.banner') }}
    </p>

                                <p class="text-xs text-gray-500">
                                    {{ $t('admin::app.catalog.categories.edit.banner-size') }}
    </p>

                                <MediaImages name="banner_path" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="banner_meta" enable-seo="true" :uploaded-images="($truthy(($translatable($page.props.category))?.banner_path) ? [{ 'id': 'banner_path', 'url': ($translatable($page.props.category))?.banner_url, 'file_name': ($translatable($page.props.category))?.banner_file_name, 'alt_text': ($translatable($page.props.category))?.banner_alt }] : [])" width="220px" />
    </div>
                        </div>
                    </div>

                    <!-- SEO Details -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.categories.edit.seo-details') }}
    </p>

                        <!-- SEO Title & Description Blade Component -->
                        <SeoPreview :meta-title-field="$cat(($core.getRequestedLocale())?.code, '[meta_title]')" :url-key-field="$cat(($core.getRequestedLocale())?.code, '[slug]')" :meta-description-field="$cat(($core.getRequestedLocale())?.code, '[meta_description]')" />
                        <div class="mt-8">
                            <!-- Meta Title -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.edit.meta-title') }}
    </FormLabel>
                                <FormControl type="text" id="meta_title" :name="$cat(($core.getRequestedLocale())?.code, '[meta_title]')" :value="($old(($core.getRequestedLocale())?.code)?.['meta_title'] ?? ((($translatable($page.props.category)) !== undefined) && !(($translatable($page.props.category)) == null) ? (($translatable($page.props.category))?.translate?.(($core.getRequestedLocale())?.code)?.['meta_title'] ?? '') : ''))" :label="$t('admin::app.catalog.categories.edit.meta-title')" :placeholder="$t('admin::app.catalog.categories.edit.meta-title')" />
                            </FormField>
                            <!-- Slug -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.catalog.categories.edit.slug') }}
    </FormLabel>
                                <v-field
                                    type="text"
                                    :name="`${($core.getRequestedLocale())?.code}[slug]`"
                                    rules="required"
                                    :value="($old(($core.getRequestedLocale())?.code)?.['slug'] ?? ((($translatable($page.props.category)) !== undefined) && !(($translatable($page.props.category)) == null) ? (($translatable($page.props.category))?.translate?.(($core.getRequestedLocale())?.code)?.['slug'] ?? '') : ''))"
                                    :label="$t('admin::app.catalog.categories.edit.slug')"
                                    v-slot="{ field }"
                                >
                                    <input
                                        type="text"
                                        :id="`${($core.getRequestedLocale())?.code}[slug]`"
                                        :name="`${($core.getRequestedLocale())?.code}[slug]`"
                                        :class="[errors[`${($core.getRequestedLocale())?.code}[slug]`] ? 'border border-red-600 hover:border-red-600' : '']"
                                        class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                        v-bind="field"
                                        :placeholder="$t('admin::app.catalog.categories.edit.slug')"
                                        v-slugify-target="{ target: $cat(($core.getRequestedLocale())?.code, '[slug]'), set: undefined }"
                                    />
                                </v-field>

                                <FormError :control-name="$cat(($core.getRequestedLocale())?.code, '[slug]')" />
    </FormField>
                            <!-- Meta Keywords -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.edit.meta-keywords') }}
    </FormLabel>
                                <FormControl type="text" :name="$cat(($core.getRequestedLocale())?.code, '[meta_keywords]')" :value="($old(($core.getRequestedLocale())?.code)?.['meta_keywords'] ?? ((($translatable($page.props.category)) !== undefined) && !(($translatable($page.props.category)) == null) ? (($translatable($page.props.category))?.translate?.(($core.getRequestedLocale())?.code)?.['meta_keywords'] ?? '') : ''))" :label="$t('admin::app.catalog.categories.edit.meta-keywords')" :placeholder="$t('admin::app.catalog.categories.edit.meta-keywords')" />
    </FormField>
                            <!-- Meta Description -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.edit.meta-description') }}
    </FormLabel>
                                <FormControl type="textarea" id="meta_description" :name="$cat(($core.getRequestedLocale())?.code, '[meta_description]')" :value="($old(($core.getRequestedLocale())?.code)?.['meta_description'] ?? ((($translatable($page.props.category)) !== undefined) && !(($translatable($page.props.category)) == null) ? (($translatable($page.props.category))?.translate?.(($core.getRequestedLocale())?.code)?.['meta_description'] ?? '') : ''))" :label="$t('admin::app.catalog.categories.edit.meta-description')" :placeholder="$t('admin::app.catalog.categories.edit.meta-description')" />
    </FormField>
    </div>
                    </div>

                </div>

                <!-- Right Section -->
                <div class="flex w-90 max-w-full flex-col gap-2">
                    <!-- Settings -->

                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.categories.edit.settings') }}
    </p>
                        </template><template #content>
                            <!-- Position -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.catalog.categories.edit.position') }}
    </FormLabel>
                                <FormControl type="text" name="position" rules="required|integer" :value="($truthy($old('position')) ? $old('position') : ($translatable($page.props.category))?.position)" :label="$t('admin::app.catalog.categories.edit.position')" :placeholder="$t('admin::app.catalog.categories.edit.enter-position')" />
                                <FormError control-name="position" />
    </FormField>
                            <!-- Display Mode  -->
                            <FormField>
                                <FormLabel class="required font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.edit.display-mode') }}
    </FormLabel>

                                <FormControl type="select" id="display_mode" class="cursor-pointer" name="display_mode" rules="required" :value="(($old('display_mode') ?? ($translatable($page.props.category))?.display_mode))" :label="$t('admin::app.catalog.categories.edit.display-mode')">
                                    <option value="products_and_description" v-bind="$attrString(((($old('display_mode') ?? ($translatable($page.props.category))?.display_mode)) == 'products_and_description' ? 'selected' : ''))" >
                                        {{ $t('admin::app.catalog.categories.edit.products-and-description') }}
    </option>

                                    <option value="products_only" v-bind="$attrString(((($old('display_mode') ?? ($translatable($page.props.category))?.display_mode)) == 'products_only' ? 'selected' : ''))" >
                                        {{ $t('admin::app.catalog.categories.edit.products-only') }}
    </option>

                                    <option value="description_only" v-bind="$attrString(((($old('display_mode') ?? ($translatable($page.props.category))?.display_mode)) == 'description_only' ? 'selected' : ''))" >
                                        {{ $t('admin::app.catalog.categories.edit.description-only') }}
    </option>
                                </FormControl>
                                <FormError control-name="display_mode" />
    </FormField>
                            <!-- Visible In Menu -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.edit.visible-in-menu') }}
    </FormLabel>

                                <FormControl type="switch" class="cursor-pointer" name="status" value="1" :label="$t('admin::app.catalog.categories.edit.visible-in-menu')" :checked="$truthy((($truthy($old('status')) ? $old('status') : ($translatable($page.props.category))?.status)))" />
    </FormField>
    </template>

                    </Accordion>

                    <!-- Filterable Attributes -->
                    <Accordion><template #header>
                            <p class="required p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.categories.edit.filterable-attributes') }}
    </p>
                        </template><template #content>
                            <template v-for="(attribute, idx1) in $values($page.props.attributes)" :key="idx1">
    <FormField class="mb-2! flex items-center gap-2.5 last:mb-0!">
                                    <FormControl type="checkbox" :id="((((attribute !== undefined) && !(attribute == null)) && (attribute?.name !== undefined)) && !(attribute?.name == null) ? attribute?.name : attribute?.admin_name)" name="attributes[]" rules="required" :value="attribute?.id" :for="((((attribute !== undefined) && !(attribute == null)) && (attribute?.name !== undefined)) && !(attribute?.name == null) ? attribute?.name : attribute?.admin_name)" :label="$t('admin::app.catalog.categories.edit.filterable-attributes')" :checked="$in(attribute?.id, (($truthy($old('attributes')) ? $old('attributes') : $list($map(($translatable($page.props.category))?.filterableAttributes, { attribute: 'id' })))))" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        :for="((((attribute !== undefined) && !(attribute == null)) && (attribute?.name !== undefined)) && !(attribute?.name == null) ? attribute?.name : attribute?.admin_name)"

                                    >
                                        {{ ((((attribute !== undefined) && !(attribute == null)) && (attribute?.name !== undefined)) && !(attribute?.name == null) ? attribute?.name : attribute?.admin_name) }}
                                    </label>
                                </FormField>
    </template>
                            <FormError control-name="attributes[]" />
    </template>

                    </Accordion>

                </div>
            </div>

        </AdminForm>
</template>
