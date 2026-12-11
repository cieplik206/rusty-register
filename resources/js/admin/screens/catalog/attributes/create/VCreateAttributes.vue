<!-- `v-create-attributes`, ported from resources/views/admin/catalog/attributes/create.html -->
<script>
import { defineComponent } from 'vue'
import { $old, $props, $t, $truthy } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateAttributes',
    data() {
        return {
            optionRowCount: 1,

            attributeType: `${$old('type')}`,

            validationType: `${$old('validation')}`,

            swatchType: 'dropdown',

            swatchAttribute: (($truthy($old('type')) ? 'true' : 'false')),

            showSwatch: false,

            isNullOptionChecked: false,

            options: [],

            locales: ($props().locales),

            swatchValue: [
                {
                    image: [],
                }
            ],
        }
    },

    computed: {
        /**
         * Whether attributes of the chosen type can be filterable.
         */
        isFilterable() {
            return this.attributeType == 'checkbox'
                || this.attributeType == 'select'
                || this.attributeType == 'multiselect'
                || this.attributeType == 'boolean'
                || this.attributeType == 'price';
        },

        /**
         * Whether attributes of the chosen type can be configurable.
         */
        isConfigurable() {
            return this.attributeType == 'select';
        },

        /**
         * Whether attributes of the chosen type can have a default value.
         */
        canHaveDefaultValue() {
            return this.attributeType == 'boolean';
        },
    },

    methods: {
        /**
         * Offer the swatch again and clear a validation only text attributes have.
         */
        onTypeChange() {
            this.swatchAttribute = true;

            if (this.attributeType !== 'text') {
                this.validationType = '';
            }
        },

        /**
         * Add the option to the list, or update it when it is being edited.
         */
        storeOptions(params, { resetForm }) {
            const sortedLocales = Object.values(this.locales).sort((a, b) => a.name.localeCompare(b.name));

            this.locales = sortedLocales.map(({ code, name }) => ({ code, name }));

            const sortedParams = sortedLocales.reduce((acc, locale) => {
                acc[locale.code] = params[locale.code] || null;
                return acc;
            }, {});

            if (params.id) {
                let foundIndex = this.options.findIndex(item => item.id === params.id);

                if (foundIndex !== -1) {
                    Object.assign(this.options[foundIndex].params, params, sortedParams);
                }
            } else {
                this.options.push({
                    id: `option_${this.optionRowCount}`,
                    params: { ...params, ...sortedParams }
                });

                params.id = `option_${this.optionRowCount}`;
                this.optionRowCount++;
            }

            const formData = new FormData(this.$refs.createOptionsForm);

            const sliderImage = formData.get("swatch_value[]");

            if (sliderImage?.name) {
                params.swatch_value = sliderImage;
            }

            this.$refs.addOptionsRow.toggle();

            if (params.swatch_value instanceof File) {
                this.setFile(params);
            }

            resetForm();
        },

        /**
         * Open the option modal with the values of the chosen option.
         */
        editModal(values) {
            values.params.id = values.id;

            this.swatchValue = {
                image: values.swatch_value_url
                ? [{ id: values.id, url: values.swatch_value_url }]
                : [],
            };

            this.$refs.modelForm.setValues(values.params);

            this.$refs.addOptionsRow.toggle();
        },

        /**
         * Remove an option once the admin has confirmed.
         */
        removeOption(id) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    this.options = this.options.filter(option => option.id !== id);

                    this.$emitter.emit('add-flash', { type: 'success', message: `${$t('admin::app.catalog.attributes.create.option-deleted')}` });
                }
            });
        },

        /**
         * Reset the null option checkbox when the modal closes.
         */
        listenModal(event) {
            if (! event.isActive) {
                this.isNullOptionChecked = false;
            }
        },

        /**
         * Put the swatch on the preview and input of its row, once the row has rendered.
         */
        setFile(event) {
            let dataTransfer = new DataTransfer();

            dataTransfer.items.add(event.swatch_value);

            setTimeout(() => {
                this.$refs['image_' + event.id].src =  URL.createObjectURL(event.swatch_value);

                this.$refs['imageInput_' + event.id].files = dataTransfer.files;
            }, 0);
        }
    },
})
</script>

<template>
                <!-- Body Content -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">

                    <!-- Left Sub Component -->
                    <div class="flex flex-1 flex-col gap-2 overflow-auto max-xl:flex-auto">
                        <!-- Label -->
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.catalog.attributes.create.label') }}
    </p>

                            <!-- Admin Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.catalog.attributes.create.admin') }}
    </FormLabel>
                                <FormControl type="text" name="admin_name" rules="required" :value="$old('admin_name')" :label="$t('admin::app.catalog.attributes.create.admin')" :placeholder="$t('admin::app.catalog.attributes.create.admin')" />
                                <FormError control-name="admin_name" />
    </FormField>
                            <!-- Locales Inputs -->
                            <template v-for="(locale, idx1) in $values($page.props.locales)" :key="idx1">
    <FormField class="last:mb-0!">
                                    <FormLabel >
                                        {{ $cat(locale?.name, ' (', $upper(locale?.code), ')') }}
                                    </FormLabel>
                                    <FormControl type="text" :name="$cat(locale?.code, '[name]')" :value="$old($cat(locale?.code, '[name]'))" :placeholder="locale?.name" />
    </FormField>
    </template>
    </div>

                        <!-- Options -->
                        <div
                            class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900"
                            v-if="swatchAttribute && (
                                attributeType == 'select'
                                || attributeType == 'multiselect'
                                || attributeType == 'checkbox'
                            )"
                        >
                            <div class="mb-3 flex items-center justify-between">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.create.options') }}
    </p>

                                <!-- Add Row Button -->
                                <div
                                    class="secondary-button text-sm"
                                    @click="$refs.addOptionsRow.toggle();swatchValue=''"
                                >
                                    {{ $t('admin::app.catalog.attributes.create.add-row') }}
    </div>
                            </div>

                            <template v-if="$truthy($error('options.*.swatch_value'))">
    <p
                                    class="mb-3 text-xs italic text-red-600"

                                >
                                    {{ ($error('options.*.swatch_value')) }}
                                </p>
                            </template>
                            <!-- For Attribute Options If Data Exist -->
                            <div class="mt-4 overflow-x-auto">
                                <div
                                    class="flex gap-4 max-sm:flex-wrap"
                                    v-if="swatchAttribute && (attributeType == 'select')"
                                >
                                    <!-- Input Options -->
                                    <FormField class="mb-2.5 w-full">
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.create.input-options') }}
    </FormLabel>
                                        <FormControl type="select" id="swatchType" name="swatch_type" :value="$old('swatch_type')" v-model="swatchType" @change="showSwatch=true">
                                            <template v-for="(swatchType, idx1) in $values($page.props.swatchTypes)" :key="idx1">
    <option :value="swatchType">
                                                    {{ $t($cat('admin::app.catalog.attributes.create.option.', swatchType)) }}
    </option>
                                            </template>
    </FormControl>
                                        <FormError class="mt-3" control-name="admin" />
    </FormField>
                                    <div class="mb-2.5 w-full">
                                        <!-- Checkbox -->
                                        <FormLabel class="invisible">
                                            {{ $t('admin::app.catalog.attributes.create.input-options') }}
    </FormLabel>
                                        <div class="mb-0! flex w-max cursor-pointer select-none items-center gap-2.5 p-1.5">
                                            <input
                                                type="checkbox"
                                                class="peer hidden"
                                                id="empty_option"
                                                name="empty_option"
                                                v-model="isNullOptionChecked"
                                                for="empty_option"
                                                @click="$refs.addOptionsRow.toggle()"
                                            />

                                            <label
                                                for="empty_option"
                                                class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                            >
                                            </label>

                                            <label
                                                for="empty_option"
                                                class="cursor-pointer text-sm font-semibold text-gray-600 dark:text-gray-300"
                                            >
                                                {{ $t('admin::app.catalog.attributes.create.create-empty-option') }}
    </label>
                                        </div>
                                    </div>
                                </div>

                                <template v-if="this.options?.length">
                                    <!-- Table Information -->
                                    <SimpleTable>
                                        <SimpleTableHead class="text-sm font-medium dark:bg-gray-800">
                                            <SimpleTableHeadRow>
                                                <!-- Draggable Icon -->
                                                <SimpleTableTh class="p-0!" />
                                                <!-- Swatch Select -->
                                                <SimpleTableTh v-if="showSwatch && (swatchType == 'color' || swatchType == 'image')">
                                                    {{ $t('admin::app.catalog.attributes.create.swatch') }}
    </SimpleTableTh>
                                                <!-- Admin Tables Heading -->
                                                <SimpleTableTh>
                                                    {{ $t('admin::app.catalog.attributes.create.admin-name') }}
    </SimpleTableTh>
                                                <!-- Locales Tables Heading -->
                                                <template v-for="(locale, idx1) in $values($page.props.locales)" :key="idx1">
    <SimpleTableTh >
                                                        {{ $cat(locale?.name, ' (', locale?.code, ')') }}
                                                    </SimpleTableTh>
    </template>
                                                <!-- Action Tables Heading -->
                                                <SimpleTableTh />
    </SimpleTableHeadRow>
    </SimpleTableHead>
                                        <!-- Draggable Component -->
                                        <draggable
                                            tag="tbody"
                                            ghost-class="draggable-ghost"
                                            handle=".icon-drag"
                                            v-bind="{animation: 200}"
                                            :list="options"
                                            item-key="id"
                                        >
                                            <template #item="{ element, index }">
                                                <SimpleTableHeadRow class="hover:bg-gray-50 dark:hover:bg-gray-950">
                                                    <!-- Draggable Icon -->
                                                    <SimpleTableTd class="px-0! text-center">
                                                        <i class="icon-drag cursor-grab text-xl transition-all group-hover:text-gray-700"></i>

                                                        <input
                                                            type="hidden"
                                                            :name="'options[' + element.id + '][position]'"
                                                            :value="index"
                                                        />
                                                    </SimpleTableTd>
                                                    <!-- Swatch Type Image / Color -->
                                                    <SimpleTableTd v-if="showSwatch && (swatchType == 'color' || swatchType == 'image')">
                                                        <!-- Swatch Image -->
                                                        <div v-if="swatchType == 'image'">
                                                            <img
                                                                :src="$asset('images/product-placeholders/front.svg')"
                                                                class="h-12.5 w-12.5 dark:mix-blend-exclusion dark:invert"
                                                                :ref="'image_' + element.id"
                                                            />

                                                            <input
                                                                type="file"
                                                                class="hidden"
                                                                :name="'options[' + element.id + '][swatch_value]'"
                                                                :ref="'imageInput_' + element.id"
                                                            />

                                                            <!-- Swatch Image SEO -->
                                                            <div class="mt-2 grid gap-1">
                                                                <input
                                                                    type="text"
                                                                    class="w-40 rounded-md border px-2 py-1.5 text-xs text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                                    :name="'options[' + element.id + '][swatch_alt]'"
                                                                    :placeholder="($t('admin::app.components.media.images.seo.alt-text'))"
                                                                />

                                                                <input
                                                                    type="text"
                                                                    class="w-40 rounded-md border px-2 py-1.5 text-xs text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                                    :name="'options[' + element.id + '][swatch_file_name]'"
                                                                    :placeholder="($t('admin::app.components.media.images.seo.file-name'))"
                                                                />
                                                            </div>
                                                        </div>

                                                        <!-- Swatch Color -->
                                                        <div v-if="swatchType == 'color'">
                                                            <div
                                                                class="h-6.25 w-6.25 rounded-md border border-gray-200 dark:border-gray-800"
                                                                :style="{ background: element.params.swatch_value }"
                                                            >
                                                            </div>

                                                            <input
                                                                type="hidden"
                                                                :name="'options[' + element.id + '][swatch_value]'"
                                                                v-model="element.params.swatch_value"
                                                            />
                                                        </div>
                                                    </SimpleTableTd>
                                                    <!-- Admin -->
                                                    <SimpleTableTd>
                                                        <p class="dark:text-white">
                                                            {{ element.params.admin_name }}
                                                        </p>

                                                        <input
                                                            type="hidden"
                                                            :name="'options[' + element.id + '][admin_name]'"
                                                            v-model="element.params.admin_name"
                                                        />
                                                    </SimpleTableTd>
                                                    <!-- Locales -->
                                                    <SimpleTableTd v-for="locale in locales">
                                                        <p class="dark:text-white">
                                                            {{ element.params[locale.code] }}
                                                        </p>

                                                        <input
                                                            type="hidden"
                                                            :name="'options[' + element.id + '][' + locale.code + '][label]'"
                                                            v-model="element.params[locale.code]"
                                                        />
                                                    </SimpleTableTd>
                                                    <!-- Action Buttons -->
                                                    <SimpleTableTd class="px-0!">
                                                        <span
                                                            class="icon-edit cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                            @click="editModal(element)"
                                                        >
                                                        </span>

                                                        <span
                                                            class="icon-delete cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                            @click="removeOption(element.id)"
                                                        >
                                                        </span>
                                                    </SimpleTableTd>
    </SimpleTableHeadRow>
    </template>
                                        </draggable>
                                    </SimpleTable>
    </template>

                                <!-- For Empty Attribute Options -->
                                <template v-else>
                                    <div class="grid justify-items-center gap-3.5 px-2.5 py-10">
                                        <!-- Attribute Option Image -->
                                        <img
                                            class="h-30 w-30 dark:mix-blend-exclusion dark:invert"
                                            :src="$asset('images/icon-add-product.svg')"
                                            :alt="$t('admin::app.catalog.attributes.create.add-attribute-options')"
                                        />

                                        <!-- Add Attribute Options Information -->
                                        <div class="flex flex-col items-center gap-1.5">
                                            <p class="text-base font-semibold text-gray-400">
                                                {{ $t('admin::app.catalog.attributes.create.add-attribute-options') }}
    </p>

                                            <p class="text-gray-400">
                                                {{ $t('admin::app.catalog.attributes.create.add-options-info') }}
    </p>
                                        </div>
                                    </div>
                                </template>
                            </div>
                        </div>
                    </div>

                    <!-- Right Sub Component -->
                    <div class="flex w-90 max-w-full flex-col gap-2">
                        <!-- General -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.create.general') }}
    </p>
                            </template><template #content>
                                <!-- Attribute Code -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.attributes.create.code') }}
    </FormLabel>
                                    <v-field
                                        type="text"
                                        name="code"
                                        rules="required"
                                        :value="$old('code')"
                                        v-slot="{ field }"
                                        :label="$t('admin::app.catalog.attributes.create.code')"
                                    >
                                        <input
                                            type="text"
                                            id="code"
                                            class="flex min-h-9.75 w-full rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 dark:hover:border-gray-400 dark:focus:border-gray-400"
                                            name="code"
                                            v-bind="field"
                                            :placeholder="$t('admin::app.catalog.attributes.create.code')"
                                        />
                                    </v-field>

                                    <FormError control-name="code" />
    </FormField>
                                <!-- Attribute Type -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.attributes.create.type') }}
    </FormLabel>
                                    <FormControl type="select" id="type" class="cursor-pointer" name="type" rules="required" :value="$old('type')" v-model="attributeType" :label="$t('admin::app.catalog.attributes.create.type')" @change="onTypeChange">
                                        <template v-for="(attributeType, idx1) in $values($page.props.attributeTypes)" :key="idx1">
    <option
                                                :value="attributeType"
                                                v-bind="$attrString((attributeType == 'text' ? 'selected' : ''))"
                                            >
                                                {{ $t($cat('admin::app.catalog.attributes.create.', attributeType)) }}
    </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="type" />
    </FormField>
                                <!-- Textarea Switcher -->
                                <FormField v-show="swatchAttribute && (attributeType == 'textarea')">
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.attributes.create.enable-wysiwyg') }}
    </FormLabel>
                                    <FormControl type="switch" name="enable_wysiwyg" value="1" :label="$t('admin::app.catalog.attributes.create.enable-wysiwyg')" />
    </FormField>
                                <!-- Default Value -->
                                <FormField class="mb-0!" v-if="canHaveDefaultValue">
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.attributes.create.default-value') }}
    </FormLabel>
                                    <FormControl type="text" name="default_value" :label="$t('admin::app.catalog.attributes.create.default-value')" />
                                    <FormError control-name="default_value" />
    </FormField>
    </template>

                        </Accordion>
                        <!-- Validations -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.create.validations') }}
    </p>
                            </template><template #content>
                                <!-- Input Validation -->
                                <FormField v-if="swatchAttribute && (attributeType == 'text')">
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.attributes.create.input-validation') }}
    </FormLabel>
                                    <FormControl type="select" class="cursor-pointer" id="validation" name="validation" :value="$old('validation')" v-model="validationType" :label="$t('admin::app.catalog.attributes.create.input-validation')" refs="validation">
                                        <template v-for="(validation, idx1) in $values($page.props.validations)" :key="idx1">
    <option :value="validation">
                                                {{ $t($cat('admin::app.catalog.attributes.create.', validation)) }}
    </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="validation" />
    </FormField>
                                <!-- REGEX -->
                                <FormField v-show="attributeType == 'text' && validationType == 'regex'">
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.attributes.create.regex') }}
    </FormLabel>
                                    <FormControl type="text" name="regex" :rules="attributeType == 'text' && validationType == 'regex' ? 'required|regex_pattern' : ''" :value="$old('regex')" :label="$t('admin::app.catalog.attributes.create.regex')" :placeholder="$t('admin::app.catalog.attributes.create.regex')" />
                                    <FormError control-name="regex" />
                                    <!-- Regex Info -->
                                    <p class="mt-2 text-xs font-medium text-gray-500 dark:text-gray-300">
                                        {{ $t('admin::app.catalog.attributes.create.regex-info') }}
    </p>
                                </FormField>
                                <!-- Is Required -->
                                    <FormField class="mb-2! flex items-center gap-2.5">
                                    <FormControl type="checkbox" id="is_required" name="is_required" value="1" for="is_required" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_required"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-required') }}
    </label>
                                </FormField>
                                <!-- Is Unique -->
                                <FormField class="mb-0! flex select-none items-center gap-2.5">
                                    <FormControl type="checkbox" id="is_unique" name="is_unique" value="1" for="is_unique" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_unique"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-unique') }}
    </label>
                                </FormField>
    </template>

                        </Accordion>
                        <!-- Configurations -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.create.configuration') }}
    </p>
                            </template><template #content>
                                    <!-- Value Per Locale -->
                                    <FormField class="mb-2! flex select-none items-center gap-2.5">
                                        <FormControl type="checkbox" id="value_per_locale" name="value_per_locale" value="1" for="value_per_locale" />
                                        <label
                                            class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                            for="value_per_locale"
                                        >
                                            {{ $t('admin::app.catalog.attributes.edit.value-per-locale') }}
    </label>

                                        <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.create.info.value-per-locale')" />
    </FormField>
                                <!-- Value Per Channel -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5">
                                    <FormControl type="checkbox" id="value_per_channel" name="value_per_channel" value="1" for="value_per_channel" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="value_per_channel"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.value-per-channel') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.create.info.value-per-channel')" />
    </FormField>
                                <!-- Use to create configurable product -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5" :class="{ 'opacity-70' : ! isConfigurable }">
                                    <FormControl type="checkbox" id="is_configurable" name="is_configurable" value="1" for="is_configurable" :disabled="! isConfigurable" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_configurable"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-configurable') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.create.info.is-configurable')" />
    </FormField>
                                <!-- Visible On Product View Page On Front End -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5">
                                    <FormControl type="checkbox" id="is_visible_on_front" name="is_visible_on_front" value="1" for="is_visible_on_front" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_visible_on_front"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-visible-on-front') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.create.info.is-visible-on-front')" />
    </FormField>
                                <!-- Attribute is Comparable -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5">
                                    <FormControl type="checkbox" id="is_comparable" name="is_comparable" value="1" for="is_comparable" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_comparable"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-comparable') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.create.info.is-comparable')" />
    </FormField>
                                <!-- Use in Layered -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5" :class="{ 'opacity-70' : ! isFilterable }">
                                    <FormControl type="checkbox" id="is_filterable" name="is_filterable" value="1" for="is_filterable" :disabled="! isFilterable" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_filterable"
                                    >
                                        {{ $t('admin::app.catalog.attributes.create.is-filterable') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.create.info.is-filterable')" />
    </FormField>
    </template>

                        </Accordion>
    </div>

                </div>

                <!-- Add Options Model Form -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div" ref="modelForm">
                    <form
                        @submit.prevent="handleSubmit($event, storeOptions)"
                        enctype="multipart/form-data"
                        ref="createOptionsForm"
                    >
                        <Dialog @toggle="listenModal" ref="addOptionsRow"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.create.add-option') }}
    </p>
                            </template><template #content>
                                <div
                                    class="grid"
                                    v-if="swatchType == 'image' || swatchType == 'color'"
                                >
                                    <!-- Image Input -->
                                    <FormField class="w-full" v-if="swatchType == 'image'">
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.create.image') }}
    </FormLabel>
                                        <FormControl type="image" name="swatch_value" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" :placeholder="$t('admin::app.catalog.attributes.create.image')" />
                                        <div class="hidden">
                                            <MediaImages name="swatch_value" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" :uploaded-images="swatchValue.image" />
    </div>

                                        <FormError control-name="swatch_value" />
    </FormField>
                                    <!-- Color Input -->
                                    <FormField class="w-2/6" v-if="swatchType == 'color'">
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.create.color') }}
    </FormLabel>
                                        <FormControl type="color" name="swatch_value" :placeholder="$t('admin::app.catalog.attributes.create.color')" />
                                        <FormError control-name="swatch_value" />
    </FormField>
    </div>

                                <div class="grid grid-cols-3 gap-4">
                                    <!-- Hidden Id Input -->
                                    <FormControl type="hidden" name="id" />
                                    <!-- Admin Input -->
                                    <FormField class="mb-2.5! w-full">
                                        <FormLabel :class="{ 'required' : ! isNullOptionChecked }">
                                            {{ $t('admin::app.catalog.attributes.create.admin') }}
    </FormLabel>
                                        <FormControl type="text" name="admin_name" :rules="{ 'required' : ! isNullOptionChecked }" :label="$t('admin::app.catalog.attributes.create.admin')" :placeholder="$t('admin::app.catalog.attributes.create.admin')" />
                                        <FormError control-name="admin_name" />
    </FormField>
                                    <!-- Locales Input -->
                                    <template v-for="(locale, idx1) in $values($page.props.locales)" :key="idx1">
    <FormField class="mb-2.5! w-full">
                                            <FormLabel :class="{ required: $core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code && !isNullOptionChecked }" >
                                                {{ locale?.name }} ({{ $upper(locale?.code) }})
                                            </FormLabel>
                                            <FormControl type="text" :name="locale?.code" :rules="{ required: $core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code && !isNullOptionChecked }" :label="locale?.name" :placeholder="locale?.name" />
                                            <FormError :control-name="locale?.code" />
    </FormField>
    </template>
    </div>
                            </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.attributes.create.option.save-btn')" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
