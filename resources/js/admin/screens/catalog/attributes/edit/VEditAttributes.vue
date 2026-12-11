<!-- `v-edit-attributes`, ported from resources/views/admin/catalog/attributes/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $in, $props, $route, $t, $translatable } from '@admin/runtime'
import VMediaImages from '../../../../components/internal/media/images/VMediaImages.vue'

export default defineComponent({
    name: 'VEditAttributes',
    components: { VMediaImages },

    data() {
        return {
            showSwatch: (($in(($translatable($props().attribute))?.type, ['select', 'checkbox', 'multiselect']) ? 'true' : 'false')),

            attributeCode: `${($translatable($props().attribute))?.code}`,

            attributeType: `${($translatable($props().attribute))?.type}`,

            swatchType: `${(($translatable($props().attribute))?.swatch_type == '' ? 'dropdown' : ($translatable($props().attribute))?.swatch_type)}`,

            isNullOptionChecked: false,

            swatchValue: [
                {
                    image: [],
                }
            ],

            optionsData: [],

            locales: ($props().locales),

            optionIsNew: true,

            optionId: 0,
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

    created () {
        this.getAttributesOption();
    },

    methods: {
        /**
         * Add the option to the list, or update it when it is being edited.
         */
        storeOptions(params, { resetForm, setValues }) {
            const lastId = this.optionsData.map(item => item.id).pop() ?? 0;

            if (! params.id) {
                params.id = `options_${lastId + 1}`;

                this.optionId++;
            }

            const formData = new FormData(this.$refs.editOptionsForm);

            const sliderImage = formData.get("swatch_value[]");

            if (sliderImage?.name) {
                params.swatch_value = sliderImage;
            }

            if (! params.swatch_value) {
                delete params.swatch_value;
            }

            let foundIndex = this.optionsData.findIndex(item => item.id === params.id);

            if (foundIndex !== -1) {
                params.isNew = String(params.id).startsWith('options_');

                this.optionsData.splice(foundIndex, 1, {
                    ...this.optionsData[foundIndex],
                    ...params,
                });
            } else {
                this.optionsData.push(params);
            }

            if (sliderImage?.name) {
                this.setFile(sliderImage, params.id);
            }

            this.$refs.addOptionsRow.toggle();

            resetForm();
        },

        /**
         * Open the option modal with the values of the chosen option.
         */
        editOptions(value) {
            this.optionIsNew = false;

            this.swatchValue = {
                image: value.swatch_value_url
                ? [{ id: value.id, url: value.swatch_value_url }]
                : [],
            };

            this.$refs.modelForm.setValues({
                id: value.id,
                admin_name: value.admin_name,
                swatch_value: value.swatch_value,
                swatch_value_url: value.swatch_value_url,
                isNew: false,
                locales: {
                    ...value.locales,
                }
            });

            this.$refs.addOptionsRow.toggle();
        },

        /**
         * Remove an option once the admin has confirmed.
         */
        removeOption(id) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    let foundIndex = this.optionsData.findIndex(item => item.id === id);

                    if (foundIndex !== -1) {
                        if (this.optionsData[foundIndex].isNew) {
                            this.optionsData.splice(foundIndex, 1);
                        } else {
                            this.optionsData[foundIndex].isDelete = true;
                        }
                    }

                    this.$emitter.emit('add-flash', { type: 'success', message: `${$t('admin::app.catalog.attributes.edit.option-deleted')}` });
                }
            });
        },

        /**
         * Reset the null option checkbox when the modal closes.
         */
        listenModel(event) {
            if (! event.isActive) {
                this.isNullOptionChecked = false;
            }
        },

        /**
         * Load the options of this attribute.
         */
        getAttributesOption() {
            this.$axios.get(`${$route('admin.catalog.attributes.options', ($translatable($props().attribute))?.id)}`)
                .then(response => {
                    let options = response.data;

                    options.forEach((option) => {
                        let row = {
                            'id': option.id,
                            'admin_name': option.admin_name,
                            'sort_order': option.sort_order,
                            'swatch_value': option.swatch_value,
                            'swatch_value_url': option.swatch_value_url,
                            'swatch_alt': option.swatch_alt,
                            'swatch_file_name': option.swatch_file_name,
                            'notRequired': '',
                            'locales': {},
                            'isNew': false,
                            'isDelete': false,
                        };

                        if (! option.label) {
                            this.isNullOptionChecked = true;
                            this.idNullOption = option.id;
                            row['notRequired'] = true;
                        } else {
                            row['notRequired'] = false;
                        }

                        option.translations.forEach((translation) => {
                            row['locales'][translation.locale] = translation.label ?? '';
                        });

                        this.optionsData.push(row);
                    });
                });
        },

        /**
         * Put the swatch on the preview and input of its row, once the row has rendered.
         */
        setFile(file, id) {
            let dataTransfer = new DataTransfer();

            dataTransfer.items.add(file);

            setTimeout(() => {
                this.$refs['image_' + id].src =  URL.createObjectURL(file);

                this.$refs['imageInput_' + id].files = dataTransfer.files;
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
                                {{ $t('admin::app.catalog.attributes.edit.label') }}
    </p>

                            <!-- Admin Name -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.catalog.attributes.edit.admin') }}
    </FormLabel>
                                <FormControl type="text" name="admin_name" rules="required" :value="($truthy($old('admin_name')) ? $old('admin_name') : ($translatable($page.props.attribute))?.admin_name)" :label="$t('admin::app.catalog.attributes.edit.admin')" :placeholder="$t('admin::app.catalog.attributes.edit.admin')" />
                                <FormError control-name="admin_name" />
    </FormField>
                            <!-- Locales Inputs -->
                            <template v-for="(locale, idx1) in $values($page.props.locales)" :key="idx1">
    <FormField class="last:mb-0!">
                                    <FormLabel >
                                        {{ $cat(locale?.name, ' (', $upper(locale?.code), ')') }}
                                    </FormLabel>
                                    <FormControl type="text" :name="$cat(locale?.code, '[name]')" :value="($old(locale?.code)?.['name'] ?? ((($translatable($page.props.attribute)) !== undefined) && !(($translatable($page.props.attribute)) == null) ? (($translatable($page.props.attribute))?.translate?.(locale?.code)?.name ?? '') : ''))" :placeholder="locale?.name" />
                                    <FormError :control-name="$cat(locale?.code, '[name]')" />
    </FormField>
    </template>
    </div>

                        <!-- Options -->
                        <div
                            :class="`box-shadow rounded-sm bg-white p-4 dark:bg-gray-900 ${($in(($translatable($page.props.attribute))?.type, ['select', 'multiselect', 'checkbox']) ? $in(($translatable($page.props.attribute))?.type, ['select', 'multiselect', 'checkbox']) : 'hidden')}`"
                            v-if="showSwatch"
                        >
                            <div class="mb-3 flex items-center justify-between">
                                <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.edit.options') }}
    </p>

                                <!-- Add Row Button -->
                                <div
                                    class="secondary-button text-sm"
                                    @click="$refs.addOptionsRow.toggle();swatchValue=''"
                                >
                                    {{ $t('admin::app.catalog.attributes.edit.add-row') }}
    </div>
                            </div>

                            <template v-if="$truthy($error('options.*.swatch_value'))">
    <p
                                    class="mb-3 text-xs italic text-red-600"

                                >
                                    {{ ($error('options.*.swatch_value')) }}
                                </p>
                            </template>
                            <!-- Swatch Changer And Empty Field Section -->
                            <div
                                class="flex items-center gap-4 max-sm:flex-wrap"
                                v-if="attributeType == 'select'"
                            >
                                <!-- Input Options -->
                                <FormField class="mb-2.5 w-full" v-if="this.showSwatch">
                                    <FormLabel for="swatchType">
                                        {{ $t('admin::app.catalog.attributes.edit.input-options') }}
    </FormLabel>
                                    <FormControl type="select" id="swatchType" name="swatch_type" v-model="swatchType" @change="showSwatch=true">
                                        <template v-for="(swatchType, idx1) in $values($page.props.swatchTypes)" :key="idx1">
    <option :value="swatchType">
                                                {{ $t($cat('admin::app.catalog.attributes.edit.option.', swatchType)) }}
    </option>
                                        </template>
    </FormControl>
                                    <FormError control-name="admin" />
    </FormField>
                                <!-- Checkbox -->
                                <div class="w-full">
                                    <div class="mb-0! flex w-max cursor-pointer select-none items-center gap-2.5">
                                        <input
                                            type="checkbox"
                                            name="empty_option"
                                            id="empty_option"
                                            for="empty_option"
                                            class="peer hidden"
                                            v-model="isNullOptionChecked"
                                            @click="$refs.addOptionsRow.toggle()"
                                        >

                                        <label
                                            for="empty_option"
                                            class="icon-uncheckbox peer-checked:icon-checked cursor-pointer rounded-md text-2xl peer-checked:text-blue-600"
                                        >
                                        </label>

                                        <label
                                            for="empty_option"
                                            class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        >
                                            {{ $t('admin::app.catalog.attributes.edit.create-empty-option') }}
    </label>
                                    </div>
                                </div>
                            </div>

                            <!-- For Attribute Options If Data Exist -->
                            <div class="mt-4 overflow-x-auto">
                                <template v-if="optionsData?.length">
                                    <template v-if="((($translatable($page.props.attribute))?.type == 'select') || (($translatable($page.props.attribute))?.type == 'multiselect')) || (($translatable($page.props.attribute))?.type == 'checkbox')">
    <!-- Table Information -->
                                        <SimpleTable>
                                            <SimpleTableHead class="text-sm font-medium dark:bg-gray-800">
                                                <SimpleTableHeadRow>
                                                    <!-- Draggable Icon -->
                                                    <SimpleTableTh class="p-0!"></SimpleTableTh>
                                                    <!-- Swatch Select -->
                                                    <SimpleTableTh v-if="showSwatch && (swatchType == 'color' || swatchType == 'image')">
                                                        {{ $t('admin::app.catalog.attributes.edit.swatch') }}
    </SimpleTableTh>
                                                    <!-- Admin Tables Heading -->
                                                    <SimpleTableTh>
                                                        {{ $t('admin::app.catalog.attributes.edit.admin-name') }}
    </SimpleTableTh>
                                                    <!-- Locales Tables Heading -->
                                                    <SimpleTableTh v-for="locale in locales" v-text="locale.name + ' (' + locale.code.toUpperCase() + ')' ">
                                                    </SimpleTableTh>
                                                    <!-- Action Tables Heading -->
                                                    <SimpleTableTh></SimpleTableTh>
    </SimpleTableHeadRow>
    </SimpleTableHead>
                                            <!-- Draggable Component -->
                                            <draggable
                                                tag="tbody"
                                                ghost-class="draggable-ghost"
                                                handle=".icon-drag"
                                                v-bind="{animation: 200}"
                                                :list="optionsData"
                                                item-key="id"
                                            >
                                                <template #item="{ element, index }">
                                                    <SimpleTableHeadRow class="hover:bg-gray-50 dark:hover:bg-gray-950" v-show="! element.isDelete">
                                                        <!-- Hidden Input -->
                                                        <input
                                                            type="hidden"
                                                            :name="'options[' + element.id + '][isNew]'"
                                                            :value="element.isNew"
                                                        >

                                                        <!-- Hidden Input -->
                                                        <input
                                                            type="hidden"
                                                            :name="'options[' + element.id + '][isDelete]'"
                                                            :value="element.isDelete"
                                                        >

                                                        <!-- Draggable Icon -->
                                                        <SimpleTableTd class="px-0! text-center">
                                                            <i class="icon-drag cursor-grab text-xl transition-all group-hover:text-gray-700"></i>

                                                            <input
                                                                type="hidden"
                                                                :name="'options[' + element.id + '][sort_order]'"
                                                                :value="index"
                                                            />
                                                        </SimpleTableTd>
                                                        <!-- Swatch Type Image / Color -->
                                                        <SimpleTableTd v-if="showSwatch && (swatchType == 'color' || swatchType == 'image')">
                                                            <!-- Swatch Image -->
                                                            <div v-if="swatchType == 'image'">
                                                                <img
                                                                    :src="element.swatch_value_url || `${$asset('images/product-placeholders/front.svg')}`"
                                                                    :alt="element.swatch_alt"
                                                                    :ref="'image_' + element.id"
                                                                    class="h-12.5 w-12.5"
                                                                >

                                                                <input
                                                                    type="file"
                                                                    :name="'options[' + element.id + '][swatch_value]'"
                                                                    class="hidden"
                                                                    :ref="'imageInput_' + element.id"
                                                                />

                                                                <!-- Swatch Image SEO -->
                                                                <div class="mt-2 grid gap-1">
                                                                    <input
                                                                        type="text"
                                                                        class="w-40 rounded-md border px-2 py-1.5 text-xs text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                                        :name="'options[' + element.id + '][swatch_alt]'"
                                                                        :placeholder="($t('admin::app.components.media.images.seo.alt-text'))"
                                                                        v-model="element.swatch_alt"
                                                                    />

                                                                    <input
                                                                        type="text"
                                                                        class="w-40 rounded-md border px-2 py-1.5 text-xs text-gray-600 transition-all hover:border-gray-400 focus:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                                        :name="'options[' + element.id + '][swatch_file_name]'"
                                                                        :placeholder="($t('admin::app.components.media.images.seo.file-name'))"
                                                                        v-model="element.swatch_file_name"
                                                                    />
                                                                </div>
                                                            </div>

                                                            <!-- Swatch Color -->
                                                            <div v-if="swatchType == 'color'">
                                                                <div
                                                                    class="h-6.25 w-6.25 rounded-md border border-gray-200 dark:border-gray-800"
                                                                    :style="{ background: element.swatch_value }"
                                                                >
                                                                </div>

                                                                <input
                                                                    type="hidden"
                                                                    :name="'options[' + element.id + '][swatch_value]'"
                                                                    v-model="element.swatch_value"
                                                                />
                                                            </div>
                                                        </SimpleTableTd>
                                                        <!-- Admin -->
                                                        <SimpleTableTd>
                                                            <p class="dark:text-white">
                                                                {{ element.admin_name }}
                                                            </p>

                                                            <input
                                                                type="hidden"
                                                                :name="'options[' + element.id + '][admin_name]'"
                                                                v-model="element.admin_name"
                                                            />
                                                        </SimpleTableTd>
                                                        <!-- Locales -->
                                                        <SimpleTableTd v-for="locale in locales">
                                                            <p class="dark:text-white">
                                                                {{ element['locales'][locale.code] }}
                                                            </p>

                                                            <input
                                                                type="hidden"
                                                                :name="'options[' + element.id + '][' + locale.code + '][label]'"
                                                                v-model="element['locales'][locale.code]"
                                                            />
                                                        </SimpleTableTd>
                                                        <!-- Actions Button -->
                                                        <SimpleTableTd class="px-0!">
                                                            <span
                                                                class="icon-edit cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-200 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                                @click="editOptions(element)"
                                                            >
                                                            </span>

                                                            <span
                                                                class="icon-delete cursor-pointer rounded-md p-1.5 text-2xl transition-all hover:bg-gray-100 dark:hover:bg-gray-800 max-sm:place-self-center"
                                                                @click="removeOption(element.id)"
                                                            >
                                                            </span>
                                                        </SimpleTableTd>
    </SimpleTableHeadRow>
    </template>
                                            </draggable>
                                        </SimpleTable>
    </template>
    </template>

                                <!-- For Empty Attribute Options -->
                                <template v-else>
                                    <div class="grid justify-items-center gap-3.5 px-2.5 py-10">
                                        <!-- Attribute Option Image -->
                                        <img
                                            class="h-30 w-30 dark:mix-blend-exclusion dark:invert"
                                            :src="$asset('images/icon-add-product.svg')"
                                            :alt="$t('admin::app.catalog.attributes.edit.add-attribute-options')"
                                        >

                                        <!-- Add Attribute Options Information -->
                                        <div class="flex flex-col items-center gap-1.5">
                                            <p class="text-base font-semibold text-gray-400">
                                                {{ $t('admin::app.catalog.attributes.edit.add-attribute-options') }}
    </p>

                                            <p class="text-gray-400">
                                                {{ $t('admin::app.catalog.attributes.edit.add-options-info') }}
    </p>
                                        </div>

                                        <!-- Add Row Button -->
                                        <div
                                            class="secondary-button text-sm"
                                            @click="$refs.addOptionsRow.toggle()"
                                        >
                                            {{ $t('admin::app.catalog.attributes.edit.add-row') }}
    </div>
                                    </div>
                                </template>
                            </div>
                        </div>
                    </div>

                    <!-- Right Sub Component -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- General -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.edit.general') }}
    </p>
                            </template><template #content>
                                <!-- Attribute Code -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.attributes.edit.code') }}
    </FormLabel>
                                    <FormControl type="text" class="cursor-not-allowed" name="code" rules="required" :value="($old('code') ?? ($translatable($page.props.attribute))?.code)" disabled="true" :label="$t('admin::app.catalog.attributes.edit.code')" :placeholder="$t('admin::app.catalog.attributes.edit.code')" />
                                    <FormControl type="hidden" name="code" :value="($translatable($page.props.attribute))?.code" />
                                    <FormError control-name="code" />
    </FormField>
                                <!-- Attribute Type -->
                                <FormField>
                                    <FormLabel class="required">
                                        {{ $t('admin::app.catalog.attributes.edit.type') }}
    </FormLabel>

                                    <FormControl type="select" id="type" class="cursor-not-allowed" name="type" rules="required" :value="(($truthy($old('type')) ? $old('type') : ($translatable($page.props.attribute))?.type))" :disabled="$truthy((($truthy($old('type')) ? $old('type') : ($translatable($page.props.attribute))?.type)))" :label="$t('admin::app.catalog.attributes.edit.type')">
                                        <template v-for="(attributeType, idx1) in $values($page.props.attributeTypes)" :key="idx1">
    <option
                                                :value="attributeType"
                                                v-bind="$attrString(((($truthy($old('type')) ? $old('type') : ($translatable($page.props.attribute))?.type)) == attributeType ? 'selected' : ''))"
                                            >
                                                {{ $t($cat('admin::app.catalog.attributes.edit.', attributeType)) }}
    </option>
                                        </template>
    </FormControl>
                                    <FormControl type="hidden" name="type" :value="($translatable($page.props.attribute))?.type" />
                                    <FormError control-name="type" />
    </FormField>
                                <!-- Textarea Switcher -->
                                <template v-if="($translatable($page.props.attribute))?.type == 'textarea'">
    <FormField>
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.edit.enable-wysiwyg') }}
    </FormLabel>
                                        <input
                                            type="hidden"
                                            name="enable_wysiwyg"
                                            value="0"
                                        />

                                        <FormControl type="switch" name="enable_wysiwyg" value="1" :label="$t('admin::app.catalog.attributes.edit.enable-wysiwyg')" :checked="$truthy((($truthy($old('enable_wysiwyg')) ? $old('enable_wysiwyg') : ($translatable($page.props.attribute))?.enable_wysiwyg)))" />
    </FormField>
    </template>
                                <!-- Default Value -->
                                <FormField class="mb-0!" v-if="canHaveDefaultValue">
                                    <FormLabel>
                                        {{ $t('admin::app.catalog.attributes.edit.default-value') }}
    </FormLabel>
                                    <FormControl type="text" name="default_value" :value="($truthy($old('default_value')) ? $old('default_value') : ($translatable($page.props.attribute))?.default_value)" :label="$t('admin::app.catalog.attributes.edit.default-value')" />
                                    <FormError control-name="default_value" />
    </FormField>
    </template>

                        </Accordion>

                        <!-- Validations -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.edit.validations') }}
    </p>
                            </template><template #content>
                                <!-- Input Validation -->
                                <template v-if="($translatable($page.props.attribute))?.type == 'text'">
    <FormField>
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.edit.input-validation') }}
    </FormLabel>
                                            <FormControl type="select" class="cursor-not-allowed" name="validation" :value="($translatable($page.props.attribute))?.validation" disabled="disabled">
                                                <template v-for="(validation, idx1) in $values($page.props.validations)" :key="idx1">
    <option :value="validation" v-bind="$attrString((($translatable($page.props.attribute))?.validation == validation ? 'selected' : ''))" >
                                                        {{ $t($cat('admin::app.catalog.attributes.edit.', validation)) }}
    </option>
                                                </template>
    </FormControl>
    </FormField>
    </template>
                                    <!-- REGEX -->
                                    <template v-if="($translatable($page.props.attribute))?.validation == 'regex'">
    <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.catalog.attributes.edit.regex') }}
    </FormLabel>
                                            <FormControl type="text" class="cursor-not-allowed" id="regex" name="regex" :value="($translatable($page.props.attribute))?.regex" :label="$t('admin::app.catalog.attributes.edit.regex')" disabled="disabled" />
                                            <!-- Regex Info -->
                                            <p class="mt-2 text-xs font-medium text-gray-500 dark:text-gray-300">
                                                {{ $t('admin::app.catalog.attributes.edit.regex-info') }}
    </p>
                                        </FormField>
    </template>
                                <!-- Is Required -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5">
                                    <FormControl type="hidden" name="is_required" :value="$truthy((($translatable($page.props.attribute))?.type == 'textarea' ? (($truthy($old('enable_wysiwyg')) ? $old('enable_wysiwyg') : ($translatable($page.props.attribute))?.enable_wysiwyg)) : (($truthy($old('type')) ? $old('type') : ($translatable($page.props.attribute))?.type))))" />
                                    <FormControl type="checkbox" name="is_required" id="is_required" for="is_required" value="1" :checked="$truthy(($old('is_required') ?? ($translatable($page.props.attribute))?.is_required))" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_required"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-required') }}
    </label>
                                </FormField>
                                <!-- Is Unique -->
                                <FormField class="mb-0! flex select-none items-center gap-2.5">
                                    <FormControl type="hidden" name="is_unique" :value="$truthy(($old('is_unique') ?? ($translatable($page.props.attribute))?.is_unique))" />
                                    <FormControl type="checkbox" id="is_unique" name="is_unique" value="1" for="is_unique" :checked="$truthy(($translatable($page.props.attribute))?.is_unique)" :disabled="$truthy(($translatable($page.props.attribute))?.is_unique)" />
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
                                    {{ $t('admin::app.catalog.attributes.edit.configuration') }}
    </p>
                            </template><template #content>
                                <!-- Value Per Locale -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5 opacity-70">

                                    <FormControl type="checkbox" id="value_per_locale" name="value_per_locale" value="1" :checked="$truthy((($old('value_per_locale') ?? ($translatable($page.props.attribute))?.value_per_locale)))" :disabled="$truthy((($old('value_per_locale') ?? ($translatable($page.props.attribute))?.value_per_locale)))" />
                                    <label
                                        class="cursor-not-allowed text-xs font-medium text-gray-600 dark:text-gray-300"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.value-per-locale') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.edit.info.value-per-locale')" />
                                    <FormControl type="hidden" name="value_per_locale" :value="$truthy((($old('value_per_locale') ?? ($translatable($page.props.attribute))?.value_per_locale)))" />
    </FormField>
                                <!-- Value Per Channel -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5 opacity-70">

                                    <FormControl type="checkbox" id="value_per_channel" name="value_per_channel" value="1" :checked="$truthy((($old('value_per_channel') ?? ($translatable($page.props.attribute))?.value_per_channel)))" :disabled="$truthy((($old('value_per_channel') ?? ($translatable($page.props.attribute))?.value_per_channel)))" />
                                    <label class="cursor-not-allowed text-xs font-medium text-gray-600 dark:text-gray-300">
                                        {{ $t('admin::app.catalog.attributes.edit.value-per-channel') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.edit.info.value-per-channel')" />
                                    <FormControl type="hidden" name="value_per_channel" :value="$truthy((($old('value_per_channel') ?? ($translatable($page.props.attribute))?.value_per_channel)))" />
    </FormField>
                                <!-- Use In Layered -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5" :class="{ 'opacity-70' : ! isFilterable }">

                                    <FormControl type="checkbox" id="is_filterable" name="is_filterable" value="1" for="is_filterable" :checked="$truthy((($old('is_filterable') ?? ($translatable($page.props.attribute))?.is_filterable)))" :disabled="! isFilterable" />
                                    <label
                                        :class="`${isFilterable ? 'cursor-pointer' : 'cursor-not-allowed'} text-xs font-medium text-gray-600 dark:text-gray-300`"
                                        for="is_filterable"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-filterable') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.edit.info.is-filterable')" />
                                    <FormControl type="hidden" name="is_filterable" :value="$truthy((($old('is_filterable') ?? ($translatable($page.props.attribute))?.is_filterable)))" />
    </FormField>
                                <!-- Use To Create Configurable Product -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5" :class="{ 'opacity-70' : ! isConfigurable }">

                                    <FormControl type="checkbox" id="is_configurable" name="is_configurable" value="1" for="is_configurable" :checked="$truthy((($old('is_configurable') ?? ($translatable($page.props.attribute))?.is_configurable)))" :disabled="! isConfigurable" />
                                    <label
                                        :class="`${isConfigurable ? 'cursor-pointer' : 'cursor-not-allowed'} text-xs font-medium text-gray-600 dark:text-gray-300`"
                                        for="is_configurable"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-configurable') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.edit.info.is-configurable')" />
                                    <FormControl type="hidden" name="is_configurable" :value="$truthy((($old('is_configurable') ?? ($translatable($page.props.attribute))?.is_configurable)))" />
    </FormField>
                                <!-- Visible On Product View Page On Front End -->
                                <FormField class="mb-2! flex select-none items-center gap-2.5">

                                    <FormControl type="checkbox" id="is_visible_on_front" name="is_visible_on_front" for="is_visible_on_front" value="1" :checked="$truthy((($old('is_visible_on_front') ?? ($translatable($page.props.attribute))?.is_visible_on_front)))" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_visible_on_front"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-visible-on-front') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.edit.info.is-visible-on-front')" />
                                    <FormControl type="hidden" name="is_visible_on_front" :value="$truthy((($old('is_visible_on_front') ?? ($translatable($page.props.attribute))?.is_visible_on_front)))" />
    </FormField>
                                <!-- Attribute Is Comparable -->
                                <FormField class="mb-0! flex select-none items-center gap-2.5">

                                    <FormControl type="checkbox" id="is_comparable" name="is_comparable" value="1" for="is_comparable" :checked="$truthy((($old('is_comparable') ?? ($translatable($page.props.attribute))?.is_comparable)))" />
                                    <label
                                        class="cursor-pointer text-xs font-medium text-gray-600 dark:text-gray-300"
                                        for="is_comparable"
                                    >
                                        {{ $t('admin::app.catalog.attributes.edit.is-comparable') }}
    </label>

                                    <AttributeFlagInfo :text="$t('admin::app.catalog.attributes.edit.info.is-comparable')" />
                                    <FormControl type="hidden" name="is_comparable" :value="$truthy((($old('is_comparable') ?? ($translatable($page.props.attribute))?.is_comparable)))" />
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
                        ref="editOptionsForm"
                    >
                        <Dialog @toggle="listenModel" ref="addOptionsRow"><template #header>
                                <p class="text-lg font-bold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.catalog.attributes.edit.add-option') }}
    </p>
                            </template><template #content>
                                <div class="grid">
                                    <!-- Image Input -->
                                    <FormField class="w-full" v-if="swatchType == 'image'">
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.edit.image') }}
    </FormLabel>
                                        <div class="hidden">
                                            <MediaImages name="swatch_value[]" accepted-types=".bmp,.jpeg,.jpg,.png,.webp" :uploaded-images="swatchValue.image" />
    </div>

                                        <v-media-images
                                            name="swatch_value"
                                            accepted-types=".bmp,.jpeg,.jpg,.png,.webp"
                                            :uploaded-images='swatchValue.image'
                                        >
                                        </v-media-images>

                                        <FormError control-name="swatch_value" />
    </FormField>
                                    <!-- Color Input -->
                                    <FormField class="w-2/6" v-if="swatchType == 'color'">
                                        <FormLabel>
                                            {{ $t('admin::app.catalog.attributes.edit.color') }}
    </FormLabel>
                                        <FormControl type="color" name="swatch_value" :placeholder="$t('admin::app.catalog.attributes.edit.color')" />
                                        <FormError control-name="swatch_value[]" />
    </FormField>
    </div>

                                <div class="grid grid-cols-3 gap-4">
                                    <!-- Hidden Input -->
                                    <FormControl type="hidden" name="id" />
                                    <!-- Hidden Input -->
                                    <FormControl type="hidden" name="isNew" :value="optionIsNew" />
                                    <!-- Admin Input -->
                                    <FormField class="mb-2.5 w-full">
                                        <FormLabel :class="{ 'required' : ! isNullOptionChecked }">
                                            {{ $t('admin::app.catalog.attributes.edit.admin') }}
    </FormLabel>
                                        <FormControl type="text" name="admin_name" :rules="{ 'required' : ! isNullOptionChecked }" :label="$t('admin::app.catalog.attributes.edit.admin')" :placeholder="$t('admin::app.catalog.attributes.edit.admin')" ref="inputAdmin" />
                                        <FormError control-name="admin_name" />
    </FormField>
                                    <!-- Locales Input -->
                                    <template v-for="(locale, idx1) in $values($page.props.locales)" :key="idx1">
    <FormField class="mb-2.5 w-full">
                                            <FormLabel :class="{ required: $core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code && !isNullOptionChecked }" >
                                                {{ locale?.name }} ({{ $upper(locale?.code) }})
                                            </FormLabel>
                                            <FormControl type="text" :name="$cat('locales.', locale?.code)" :rules="{ required: $core.getDefaultLocaleCodeFromDefaultChannel() == locale?.code && !isNullOptionChecked }" :label="locale?.name" :placeholder="locale?.name" />
                                            <FormError :control-name="$cat('locales.', locale?.code)" />
    </FormField>
    </template>
    </div>
                            </template><template #footer>
                                <!-- Save Button -->
                                <Button button-type="button" class="primary-button" :title="$t('admin::app.catalog.attributes.edit.option.save-btn')" />
    </template>
                            <!-- Modal Header -->

                            <!-- Modal Content -->

                            <!-- Modal Footer -->

                        </Dialog>
    </form>
                </AdminForm>        
</template>
