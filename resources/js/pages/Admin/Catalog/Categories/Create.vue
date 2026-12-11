<!-- Ported from resources/views/admin/catalog/categories/create.html -->
<script setup lang="ts">
import { Head } from '@inertiajs/vue3'
import VDescription from '../../../../admin/screens/catalog/categories/create/VDescription.vue'
</script>

<template>
    <Head :title="$t('admin::app.catalog.categories.create.title')" />

        <!-- Category Create Form -->
        <AdminForm :action="$route('admin.catalog.categories.store')" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">

            <div class="flex items-center justify-between gap-4 max-sm:flex-wrap">
                <p class="text-xl font-bold text-gray-800 dark:text-white">
                    {{ $t('admin::app.catalog.categories.create.title') }}
    </p>

                <div class="flex items-center gap-x-2.5">
                    <!-- Back Button -->
                    <a
                        :href="$route('admin.catalog.categories.index')"
                        class="transparent-button hover:bg-gray-200 dark:text-white dark:hover:bg-gray-800"
                    >
                        {{ $t('admin::app.catalog.categories.create.back-btn') }}
    </a>

                    <!-- Save Button -->
                    <button
                        type="submit"
                        class="primary-button"
                    >
                        {{ $t('admin::app.catalog.categories.create.save-btn') }}
    </button>
                </div>
            </div>

            <!-- Full Panel -->
            <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">

                <!-- Left Section -->
                <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">

                    <!-- General -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.categories.create.general') }}
    </p>

                        <!-- Locales -->
                        <FormControl type="hidden" name="locale" value="all" />
                        <!-- Name -->
                        <FormField>
                            <FormLabel class="required">
                                {{ $t('admin::app.catalog.categories.create.name') }}
    </FormLabel>
                            <v-field
                                type="text"
                                name="name"
                                rules="required"
                                :value="$old('name')"
                                v-slot="{ field, errors }"
                                :label="$t('admin::app.catalog.categories.create.name')"
                            >
                                <input
                                    type="text"
                                    id="name"
                                    :class="[errors.length ? 'border border-red-600 hover:border-red-600' : '']"
                                    class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                    name="name"
                                    v-bind="field"
                                    :placeholder="$t('admin::app.catalog.categories.create.name')"
                                    v-slugify-target:slug="setValues"
                                />
                            </v-field>

                            <FormError control-name="name" />
    </FormField>
                        <div>
                            <!-- Parent category -->
                            <label class="mb-2.5 block text-xs font-medium leading-6 text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.categories.create.parent-category') }}
    </label>

                            <!-- Radio select button -->
                            <div class="flex flex-col gap-3">
                                <TreeView input-type="radio" id-field="id" name-field="parent_id" value-field="id" :items="JSON.stringify($page.props.categories)" :fallback-locale="$config('app.fallback_locale')" />
    </div>
                        </div>
                    </div>

                    <!-- Description and images -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.categories.create.description-and-images') }}
    </p>

                        <!-- Description -->
                        <v-description v-slot="{ isDescriptionRequired }">
                            <FormField>
                                <FormLabel :class="{ 'required' : isDescriptionRequired}">
                                    {{ $t('admin::app.catalog.categories.create.description') }}
    </FormLabel>
                                <FormControl type="textarea" id="description" class="description" name="description" :rules="{ 'required' : isDescriptionRequired}" :value="$old('description')" :label="$t('admin::app.catalog.categories.create.description')" :tinymce="true" />
                                <FormError control-name="description" />
    </FormField>
    </v-description>

                        <div class="flex pt-5">
                            <!-- Add Logo -->
                            <div class="flex w-2/5 flex-col gap-2">
                                <p class="font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.create.logo') }}
    </p>

                                <p class="text-xs text-gray-500">
                                    {{ $t('admin::app.catalog.categories.create.logo-size') }}
    </p>

                                <MediaImages name="logo_path" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="logo_meta" enable-seo="true" />
    </div>

                            <!-- Add Banner -->
                            <div class="flex w-3/5 flex-col gap-2">
                                <p class="font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.create.banner') }}
    </p>

                                <p class="text-xs text-gray-500">
                                    {{ $t('admin::app.catalog.categories.create.banner-size') }}
    </p>

                                <MediaImages name="banner_path" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" meta-name="banner_meta" enable-seo="true" width="220px" />
    </div>
                        </div>
                    </div>

                    <!-- SEO Details -->
                    <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                        <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                            {{ $t('admin::app.catalog.categories.create.seo-details') }}
    </p>

                        <!-- SEO Title & Description Blade Component -->
                        <SeoPreview meta-title-field="meta_title" url-key-field="slug" meta-description-field="meta_description" />
                        <div class="mt-8">
                            <!-- Meta Title -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.create.meta-title') }}
    </FormLabel>
                                <FormControl type="text" id="meta_title" name="meta_title" :value="$old('meta_title')" :label="$t('admin::app.catalog.categories.create.meta-title')" :placeholder="$t('admin::app.catalog.categories.create.meta-title')" />
    </FormField>
                            <!-- Slug -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.catalog.categories.create.slug') }}
    </FormLabel>
                                <v-field
                                    type="text"
                                    name="slug"
                                    rules="required"
                                    :value="$old('slug')"
                                    :label="$t('admin::app.catalog.categories.create.slug')"
                                    v-slot="{ field, errors }"
                                >
                                    <input
                                        type="text"
                                        id="slug"
                                        :class="[errors.length ? 'border border-red-600 hover:border-red-600' : '']"
                                        class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                        name="slug"
                                        v-bind="field"
                                        :placeholder="$t('admin::app.catalog.categories.create.slug')"
                                        v-slugify-target:slug
                                    />
                                </v-field>

                                <FormError control-name="slug" />
    </FormField>
                            <!-- Meta Keywords -->
                            <FormField>
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.create.meta-keywords') }}
    </FormLabel>
                                <FormControl type="text" name="meta_keywords" :value="$old('meta_keywords')" :label="$t('admin::app.catalog.categories.create.meta-keywords')" :placeholder="$t('admin::app.catalog.categories.create.meta-keywords')" />
    </FormField>
                            <!-- Meta Description -->
                            <FormField class="mb-0!">
                                <FormLabel>
                                    {{ $t('admin::app.catalog.categories.create.meta-description') }}
    </FormLabel>
                                <FormControl type="textarea" id="meta_description" name="meta_description" :value="$old('meta_description')" :label="$t('admin::app.catalog.categories.create.meta-description')" :placeholder="$t('admin::app.catalog.categories.create.meta-description')" />
    </FormField>
    </div>
                    </div>

                </div>

                <!-- Right Section -->
                <div class="flex w-90 max-w-full flex-col gap-2">
                    <!-- Settings -->

                    <Accordion><template #header>
                            <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.categories.create.settings') }}
    </p>
                        </template><template #content>
                            <!-- Position -->
                            <FormField>
                                <FormLabel class="required text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.create.position') }}
    </FormLabel>
                                <FormControl type="text" name="position" rules="required|integer" :value="$old('position')" :label="$t('admin::app.catalog.categories.create.position')" :placeholder="$t('admin::app.catalog.categories.create.enter-position')" />
                                <FormError control-name="position" />
    </FormField>
                            <!-- Display Mode  -->
                            <FormField>
                                <FormLabel class="required font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.create.display-mode') }}
    </FormLabel>
                                <FormControl type="select" id="display_mode" class="cursor-pointer" name="display_mode" rules="required" value="products_and_description" :label="$t('admin::app.catalog.categories.create.display-mode')">
                                    <!-- Options -->
                                    <option value="products_and_description">
                                        {{ $t('admin::app.catalog.categories.create.products-and-description') }}
    </option>

                                    <option value="products_only">
                                        {{ $t('admin::app.catalog.categories.create.products-only') }}
    </option>

                                    <option value="description_only">
                                        {{ $t('admin::app.catalog.categories.create.description-only') }}
    </option>
                                </FormControl>
                                <FormError control-name="display_mode" />
    </FormField>
                            <!-- Visible in menu -->
                            <FormField>
                                <FormLabel class="font-medium text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.categories.create.visible-in-menu') }}
    </FormLabel>
                                <FormControl type="switch" class="cursor-pointer" name="status" value="1" :label="$t('admin::app.catalog.categories.create.visible-in-menu')" />
    </FormField>
    </template>

                    </Accordion>

                    <!-- Filterable Attributes -->
                    <Accordion><template #header>
                            <p class="required p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.categories.create.filterable-attributes') }}
    </p>
                        </template><template #content>
                            <template v-for="(attribute, idx1) in $values($page.props.attributes)" :key="idx1">
    <FormField class="mb-2! flex select-none items-center gap-2.5 last:mb-0!">
                                    <FormControl type="checkbox" :id="((((attribute !== undefined) && !(attribute == null)) && (attribute?.name !== undefined)) && !(attribute?.name == null) ? attribute?.name : attribute?.admin_name)" name="attributes[]" rules="required" :value="attribute?.id" :label="$t('admin::app.catalog.categories.create.filterable-attributes')" :for="((((attribute !== undefined) && !(attribute == null)) && (attribute?.name !== undefined)) && !(attribute?.name == null) ? attribute?.name : attribute?.admin_name)" :checked="$in(attribute?.id, $old('attributes', []))" />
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
