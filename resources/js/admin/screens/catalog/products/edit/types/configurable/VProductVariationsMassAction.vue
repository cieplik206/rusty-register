<!-- `v-product-variations-mass-action`, ported from resources/views/admin/catalog/products/edit/types/configurable.html -->
<script>
import { defineComponent } from 'vue'
import { $props, $t } from '@admin/runtime'
import VMediaImages from '../../../../../../components/internal/media/images/VMediaImages.vue'

export default defineComponent({
    name: 'VProductVariationsMassAction',
    components: { VMediaImages },

    props: ['superAttributes', 'variants'],

    data() {
        return {
            inventorySources: (($props().activeInventorySources)),

            selectedType: '',

            tempSelectedVariants: [],

            updateTypes: {
                editName: {
                    key: 'editName',
                    value: 'name',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.edit-names')}`
                },

                editSku: {
                    key: 'editSku',
                    value: 'sku',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.edit-sku')}`
                },

                editPrices: {
                    key: 'editPrices',
                    value: 'price',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.edit-prices')}`
                },

                editInventories: {
                    key: 'editInventories',
                    value: 'edit-inventories',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.edit-inventories')}`
                },

                editWeight: {
                    key: 'editWeight',
                    value: 'weight',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.edit-weight')}`,
                },

                editStatus: {
                    key: 'editStatus',
                    value: 'status',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.edit-status')}`,
                },

                addImages: {
                    key: 'addImages',
                    value: 'images',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.add-images')}`,
                    images: []
                },

                removeImages: {
                    key: 'removeImages',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.remove-images')}`,
                    value: 'remove-images',
                },

                removeVariants: {
                    key: 'removeVariants',
                    value: 'remove-variants',
                    title: `${$t('admin::app.catalog.products.edit.types.configurable.mass-edit.remove-variants')}`,
                }
            },
        };
    },

    computed: {
        /**
         * The variants the admin has selected.
         */
        selectedVariants() {
            return this.variants.filter((variant) => {
                variant.temp_images = [];

                return variant.selected;
            });
        },
    },

    watch: {
        selectedVariants(newSelectedVariants) {
            this.tempSelectedVariants = JSON.parse(JSON.stringify(newSelectedVariants));
        },
    },

    mounted() {
        this.tempSelectedVariants = this.selectedVariants;
    },

    methods: {
        /**
         * The options of an attribute that at least one variant uses.
         */
        usedAttributeOptions(attribute) {
            const options = [];

            for (const option of attribute.options) {
                if (this.variants.some(variant => variant[attribute.code] === option.id)) {
                    if (! options.includes(option)) {
                        options.push(option);
                    }
                }
            }

            return options;
        },

        /**
         * Select every variant, or clear the selection if any variant is selected.
         */
        selectAll() {
            let isSelected = this.selectedVariants.length <= 0;

            this.variants.forEach(variant => variant.selected = isSelected);
        },

        /**
         * Toggle the selection of the variants holding an attribute option.
         */
        selectVariantsByAttributeOption(attribute, option) {
            let isAttributeOptionChecked = this.isAttributeOptionChecked(attribute, option);

            this.variants.forEach((variant) => {
                if (variant[attribute.code] == option.id) {
                    variant.selected = ! isAttributeOptionChecked;
                }
            });
        },

        /**
         * Whether every variant holding an attribute option is selected.
         */
        isAttributeOptionChecked(attribute, option) {
            let variants = this.variants.filter((variant) => variant[attribute.code] == option.id);

            if (! variants.length) {
                return false;
            }

            let isSelected = true;

            variants.forEach((variant) => {
                if (! variant.selected) {
                    isSelected = false;
                }
            });

            return isSelected;
        },

        /**
         * Start a mass action once the admin has confirmed, opening the drawer where it needs input.
         */
        edit(type) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    this.selectedType = type;

                    if ([
                        'editName',
                        'editSku',
                        'editPrices',
                        'editInventories',
                        'editWeight',
                        'editStatus',
                        'addImages',
                    ].includes(type)) {
                        this.$refs.updateVariantsDrawer.open();
                    } else {
                        this[this.selectedType]();
                    }
                }
            });
        },

        /**
         * Apply the drawer's values to the working copy of the selected variants.
         */
        update(params) {
            switch (this.selectedType) {
                case 'addImages':
                    this.tempSelectedVariants.forEach((variant) => {
                        if (this.updateTypes.addImages.images.length) {
                            variant.images = variant.images.concat(this.updateTypes.addImages.images);

                            variant.images.temp_images = [];

                            this.updateTypes.addImages.images.forEach(element => {
                                variant.temp_images.push(element);
                            });
                        } else {
                            variant.images = variant.images.concat(variant.temp_images);
                        }

                        variant.temp_images = [];
                    });

                    break;

                case 'editInventories': 
                    this.tempSelectedVariants.forEach((variant) => {
                        variant.inventories = {
                            ...variant?.inventories,
                            ...(params?.inventories ?? params[`variants[variant_${variant.id}]`]),
                        };
                    });

                    break;

                default:
                    this.tempSelectedVariants.forEach((variant) => {
                        let updateType = this.updateTypes[this.selectedType].value;

                        variant[updateType] = params[updateType] ?? params[`variants[variant_${variant.id}]`];
                    });

                    break;
            }
        },

        /**
         * Apply the mass action to the selected variants and clear the selection.
         */
        updateAll(params) {
            this[this.selectedType](params);

            this.$refs.updateVariantsDrawer.close();

            this.selectedVariants.forEach((variant) => variant.selected = false);
        },

        /**
         * Copy the edited prices onto the selected variants.
         */
        editPrices(params) {
            this.selectedVariants.forEach((variant) => {
                variant.price = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'price'
                });
            });
        },

        /**
         * Copy the edited inventories onto the selected variants.
         */
        editInventories(params) {
            this.selectedVariants.forEach((variant) => {
                variant.inventories = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'inventories'
                })
            });
        },

        /**
         * Copy the edited weights onto the selected variants.
         */
        editWeight(params) {
            this.selectedVariants.forEach((variant) => {
                variant.weight = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'weight'
                });
            });
        },

        /**
         * Copy the edited names onto the selected variants.
         */
        editName(params) {
            this.selectedVariants.forEach((variant) => {
                variant.name = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'name'
                });
            });
        },

        /**
         * Copy the edited SKUs onto the selected variants.
         */
        editSku(params) {
            this.selectedVariants.forEach((variant) => {
                variant.sku = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'sku'
                });
            });
        },

        /**
         * Copy the edited statuses onto the selected variants.
         */
        editStatus(params) {
            this.selectedVariants.forEach((variant) => {
                variant.status = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'status'
                });
            });
        },

        /**
         * Add the picked images to the selected variants.
         */
        addImages(params) {
            this.selectedVariants.forEach((variant) => {
                let correspondingTempVariantTempImages = this.findVariantByAttribute({
                    id: variant.id,
                    name: 'temp_images'
                });

                let images = [
                    ...this.updateTypes.addImages.images,
                    ...(correspondingTempVariantTempImages || [])
                ];

                variant.images = variant.images.concat(images);

                if (images.length) {
                    variant.temp_images.push(...images);
                }

                variant.temp_images = [];
            });

            this.updateTypes.addImages.images = [];
        },

        /**
         * Remove all images from the selected variants.
         */
        removeImages() {
            this.selectedVariants.forEach((variant) => {
                variant.images = [];

                variant.selected = false;
            });
        },

        /**
         * Remove the selected variants.
         */
        removeVariants() {
            this.selectedVariants.forEach((variant) => {
                if (variant.selected) {
                    let index = this.variants.indexOf(variant);

                    this.variants.splice(index, 1);
                }
            });
        },

        /**
         * The admin name of an attribute option.
         */
        optionName(attribute, optionId) {
            return attribute.options.find((option) => option.id == optionId)?.admin_name;
        },

        /**
         * Read a value from the working copy of a variant.
         */
        findVariantByAttribute(attribute) {
            return this.tempSelectedVariants.find(tempVariant => tempVariant.id === attribute.id)?.[attribute.name];
        },
    },
})
</script>

<template>
            <!-- Mass Actions -->
            <div class="flex items-center gap-1.5 px-4">
                <span
                    class="icon-uncheckbox flex cursor-pointer select-none text-2xl"
                    :class="{
                        'icon-checked! text-blue-600': variants.length == selectedVariants.length,
                        'icon-checkbox-partial! text-blue-600': selectedVariants.length && variants.length != selectedVariants.length
                    }"
                    for="select-all-variants"
                    @click="selectAll"
                >
                </span>

                <!-- Attribute Options Selector -->
                <Dropdown v-bind:close-on-click="false" :slot-attrs="{ 'content': { 'class': 'px-0 py-4' } }"><template #toggle>
                        <button
                            type="button"
                            class="flex cursor-pointer items-center rounded-md p-1.5 text-xs font-semibold text-blue-600 transition-all hover:bg-gray-100 focus:bg-gray-100 dark:hover:bg-gray-950"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.select-variants') }}
                            <i class="icon-sort-down text-2xl text-blue-600"></i>
                        </button>
                    </template><template #content>
                        <template v-for="attribute in superAttributes">
                            <label
                                class="flex cursor-pointer select-none items-center gap-2.5 px-5 py-2 text-sm text-gray-600 hover:bg-gray-100 dark:text-gray-300 dark:hover:bg-gray-950"
                                :for="'attribute_' + attribute.id + '_option_' + option.id"
                                v-for="option in usedAttributeOptions(attribute)"
                            >
                                <div class="flex select-none">
                                    <input
                                        type="checkbox"
                                        :id="'attribute_' + attribute.id + '_option_' + option.id"
                                        class="peer hidden"
                                        :checked="isAttributeOptionChecked(attribute, option)"
                                        @change="selectVariantsByAttributeOption(attribute, option)"
                                    >

                                    <label
                                        class="icon-uncheckbox peer-checked:icon-checked cursor-pointer text-2xl peer-checked:text-blue-600"
                                        :for="'attribute_' + attribute.id + '_option_' + option.id"
                                    >
                                    </label>
                                </div>

                                <div class="flex items-center gap-1.5">
                                    <span class="text-gray-800 dark:text-white">
                                        {{ attribute.admin_name }}
                                    </span>

                                    <i class="icon-sort-right text-lg"></i>

                                    {{ option.admin_name }}
                                </div>
                            </label>
                        </template>
                    </template>
                    <!-- Dropdown Toggler -->

                    <!-- Dropdown Content -->

                </Dropdown>
                <!-- Actions Selector -->
                <Dropdown v-if="selectedVariants.length"><template #toggle>
                        <button
                            type="button"
                            class="flex cursor-pointer items-center rounded-md p-1.5 text-xs font-semibold text-blue-600 transition-all hover:bg-gray-100 focus:bg-gray-100 dark:hover:bg-gray-950"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.select-action') }}
                            <i class="icon-sort-down text-2xl text-blue-600"></i>
                        </button>
                    </template><template #menu>
                        <DropdownItem v-for="type in updateTypes" @click="edit(type.key)">
                            {{ type.title }}
                        </DropdownItem>
    </template>
                    <!-- Dropdown Toggler -->

                    <!-- Dropdown Content -->

                </Dropdown>
                <!-- Edit Drawer -->
                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                    <form @submit="handleSubmit($event, updateAll)">
                        <!-- Edit Drawer -->
                        <Drawer ref="updateVariantsDrawer" class="text-left" :slot-attrs="{ 'content': { 'class': 'p-4' } }"><template #header>
                                <div class="flex items-center justify-between">
                                    <p class="text-xl font-medium dark:text-white">
                                        {{ updateTypes[selectedType].title }}
                                    </p>

                                    <button
                                        class="primary-button ltr:mr-11 rtl:ml-11"
                                        type="submit"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.configurable.edit.save-btn') }}
    </button>
                                </div>
                            </template><template #content>
                                <AdminForm v-slot="{ meta, errors, handleSubmit }" as="div">
                                    <form @submit="handleSubmit($event, update)">
                                        <!-- Mass Update -->
                                        <template v-if="selectedType == 'editPrices'">
                                            <div class="border-b pb-2.5 dark:border-gray-800">
                                                <div class="flex items-end gap-2.5">
                                                    <FormField class="mb-0! flex-1">
                                                        <FormLabel class="required">
                                                            {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-sku') }}
    </FormLabel>
                                                        <div class="relative">
                                                            <span
                                                                class="absolute top-1/2 -translate-y-1/2 text-gray-500 ltr:left-4 rtl:right-4"

                                                            >
                                                                {{ $core.currencySymbol($core.getBaseCurrencyCode()) }}
                                                            </span>

                                                            <FormControl type="text" class="ltr:pl-8 rtl:pr-8" name="price" :rules="{required: true, decimal: true, min_value: 0}" :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.price')" />
    </div>
                                                    </FormField>
                                                    <button class="secondary-button">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-btn') }}
    </button>
                                                </div>

                                                <FormError control-name="price" />
    </div>
                                        </template>

                                        <template v-if="selectedType == 'editInventories'">
                                            <div class="border-b pb-2.5 dark:border-gray-800">
                                                <div class="mb-2.5 grid grid-cols-3 gap-4">
                                                    <FormField class="mb-0!" v-for="inventorySource in inventorySources">
                                                        <FormLabel>
                                                            {{ inventorySource.name }}
                                                        </FormLabel>
                                                        <v-field
                                                            type="text"
                                                            :name="'inventories[' + inventorySource.id + ']'"
                                                            value="0"
                                                            class="flex min-h-9.75 w-full rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                            :class="[errors['inventories[' + inventorySource.id + ']'] ? 'border border-red-500' : '']"
                                                            rules="required|numeric|min:0"
                                                            :label="inventorySource.name"
                                                        >
                                                        </v-field>

                                                        <v-error-message
                                                            :name="'inventories[' + inventorySource.id + ']'"
                                                            v-slot="{ message }"
                                                        >
                                                            <p class="mt-1 text-xs italic text-red-600">
                                                                {{ message }}
                                                            </p>
                                                        </v-error-message>
                                                    </FormField>
    </div>

                                                <button class="secondary-button">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-btn') }}
    </button>
                                            </div>
                                        </template>

                                        <template v-if="selectedType == 'addImages'">
                                            <div class="border-b pb-2.5 dark:border-gray-800">
                                                <v-media-images
                                                    name="images"
                                                    accepted-types=".bmp,.jpeg,.jpg,.png,.webp"
                                                    class="mb-2.5"
                                                    v-bind:allow-multiple="true"
                                                    :uploaded-images="updateTypes[selectedType].images"
                                                >
                                                </v-media-images>

                                                <button class="secondary-button">
                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-btn') }}
    </button>
                                            </div>
                                        </template>

                                        <template v-if="selectedType == 'editWeight'">
                                            <div class="border-b pb-2.5 dark:border-gray-800">
                                                <div class="flex items-end gap-2.5">
                                                    <FormField class="mb-0! flex-1">
                                                        <FormLabel>
                                                            {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-weight') }}
    </FormLabel>
                                                        <div class="relative">
                                                            <FormControl type="text" name="weight" :rules="{ required: true, regex: /^([0-9]*[1-9][0-9]*(\.[0-9]+)?|[0]+\.[0-9]*[1-9][0-9]*)$/ }" value="0" :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.weight')" />
    </div>
                                                    </FormField>
                                                    <button class="secondary-button">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-btn') }}
    </button>
                                                </div>

                                                <FormError control-name="weight" />
    </div>
                                        </template>

                                        <template v-if="selectedType == 'editName'">
                                            <div class="border-b pb-2.5 dark:border-gray-800">
                                                <div class="flex items-end gap-2.5">
                                                    <FormField class="mb-0! flex-1">
                                                        <FormLabel>
                                                            {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-name') }}
    </FormLabel>
                                                        <div class="relative">
                                                            <FormControl type="text" name="name" :rules="{ required: true }" :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.name')" />
    </div>
                                                    </FormField>
                                                    <button class="secondary-button">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-btn') }}
    </button>
                                                </div>

                                                <FormError control-name="name" />
    </div>
                                        </template>

                                        <template v-if="selectedType == 'editStatus'">
                                            <div class="border-b pb-2.5 dark:border-gray-800">
                                                <div class="flex items-end gap-2.5">
                                                    <FormField class="mb-0! flex-1">
                                                        <FormLabel>
                                                            {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-status') }}
    </FormLabel>
                                                        <div class="relative">
                                                            <FormControl type="select" name="status" :rules="{ required: true }" :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.status')">
                                                                <option value="1">
                                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.enabled') }}
    </option>

                                                                <option value="0">
                                                                    {{ $t('admin::app.catalog.products.edit.types.configurable.edit.disabled') }}
    </option>
                                                            </FormControl>
    </div>
                                                    </FormField>
                                                    <button class="secondary-button">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.mass-edit.apply-to-all-btn') }}
    </button>
                                                </div>

                                                <FormError control-name="name" />
    </div>
                                        </template>
                                    </form>
                                </AdminForm>
                                <div
                                    class="border-b py-4 last:border-b-0 dark:border-gray-800"
                                    :class="{'grid grid-cols-2 items-center justify-between gap-3': [
                                            'editName', 'editSku',
                                    ].includes(selectedType), 'flex items-center justify-between' : [
                                        'editWeight', 'editPrices', 'editStatus',
                                    ].includes(selectedType)}"
                                    v-for="variant in tempSelectedVariants"
                                >
                                    <FormLabel class="required">
                                        <div class="text-sm text-gray-800">
                                            <span
                                                class="after:content-['_/_'] last:after:content-[''] dark:text-white"
                                                v-for='(attribute, index) in superAttributes'
                                            >
                                                {{ optionName(attribute, variant[attribute.code]) }}
                                            </span>
                                        </div>
                                    </FormLabel>
                                    <template v-if="selectedType == 'editPrices'">
                                        <FormField class="mb-0 max-w-28.75 flex-1">
                                            <div class="relative">
                                                <span
                                                    class="absolute top-1/2 -translate-y-1/2 text-gray-500 ltr:left-4 rtl:right-4"

                                                >
                                                    {{ $core.currencySymbol($core.getBaseCurrencyCode()) }}
                                                </span>

                                                <v-field
                                                    type="text"
                                                    class="flex min-h-9.75 w-full rounded-md border bg-white py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 ltr:pl-8 rtl:pr-8"
                                                    :class="[errors['variants[variant_' + variant.id + ']'] ? 'border border-red-500' : '']"
                                                    :name="'variants[variant_' + variant.id + ']'"
                                                    :rules="{required: true, decimal: true, min_value: 0}"
                                                    v-model="variant.price"
                                                    :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.price')"
                                                >
                                                </v-field>
                                            </div>

                                            <v-error-message
                                                :name="'variants[variant_' + variant.id + ']'"
                                                v-slot="{ message }"
                                            >
                                                <p class="mt-1 text-xs italic text-red-600">
                                                    {{ message }}
                                                </p>
                                            </v-error-message>
                                        </FormField>
    </template>

                                    <template v-if="selectedType == 'editWeight'">
                                        <FormField class="mb-0 max-w-28.75 flex-1">
                                            <div class="relative">
                                                <v-field
                                                    type="text"
                                                    class="flex min-h-9.75 w-full rounded-md border bg-white py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 ltr:pl-2.5 rtl:pr-2.5"
                                                    :class="[errors['variants[variant_' + variant.id + ']'] ? 'border border-red-500' : '']"
                                                    :name="'variants[variant_' + variant.id + ']'"
                                                    ::rules="{ required: true, regex: /^([0-9]*[1-9][0-9]*(\.[0-9]+)?|[0]+\.[0-9]*[1-9][0-9]*)$/ }"
                                                    v-model="variant.weight"
                                                    :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.weight')"
                                                >
                                                </v-field>
                                            </div>

                                            <v-error-message
                                                :name="'variants[variant_' + variant.id + ']'"
                                                v-slot="{ message }"
                                            >
                                                <p class="mt-1 text-xs italic text-red-600">
                                                    {{ message }}
                                                </p>
                                            </v-error-message>
                                        </FormField>
    </template>

                                    <template v-if="selectedType == 'editStatus'">
                                        <FormField class="mb-0 max-w-28.75 flex-1">
                                            <div class="relative">
                                                <v-field
                                                    as="select"
                                                    class="custom-select flex min-h-9.75 w-full rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                    :class="[errors['variants[variant_' + variant.id + ']'] ? 'border border-red-500' : '']"
                                                    :name="'variants[variant_' + variant.id + ']'"
                                                    ::rules="{ required: true, regex: /^([0-9]*[1-9][0-9]*(\.[0-9]+)?|[0]+\.[0-9]*[1-9][0-9]*)$/ }"
                                                    v-model="variant.status"
                                                    :label="$t('admin::app.catalog.products.edit.types.configurable.edit.enabled')"
                                                >
                                                    <option value="1">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.edit.enabled') }}
    </option>

                                                    <option value="0">
                                                        {{ $t('admin::app.catalog.products.edit.types.configurable.edit.disabled') }}
    </option>
                                                </v-field>
                                            </div>

                                            <v-error-message
                                                :name="'variants[variant_' + variant.id + ']'"
                                                v-slot="{ message }"
                                            >
                                                <p class="mt-1 text-xs italic text-red-600">
                                                    {{ message }}
                                                </p>
                                            </v-error-message>
                                        </FormField>
    </template>

                                    <template v-if="selectedType == 'editName'">
                                        <FormField class="mb-0 flex-1" :class="{
                                                'max-w-28.75' : selectedType !== 'editName',
                                                'mb-0!': selectedType === 'editName'
                                            }">
                                            <div class="relative">
                                                <v-field
                                                    type="text"
                                                    class="flex min-h-9.75 w-full rounded-md border bg-white py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 ltr:pl-2.5 rtl:pr-2.5"
                                                    :class="[errors['variants[variant_' + variant.id + ']'] ? 'border border-red-500' : '']"
                                                    :name="'variants[variant_' + variant.id + ']'"
                                                    ::rules="{ required: true, regex: /^([0-9]*[1-9][0-9]*(\.[0-9]+)?|[0]+\.[0-9]*[1-9][0-9]*)$/ }"
                                                    v-model="variant.name"
                                                    :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.variant-name')"
                                                >
                                                </v-field>
                                            </div>

                                            <v-error-message
                                                :name="'variants[variant_' + variant.id + ']'"
                                                v-slot="{ message }"
                                            >
                                                <p class="mt-1 text-xs italic text-red-600">
                                                    {{ message }}
                                                </p>
                                            </v-error-message>
                                        </FormField>
    </template>

                                    <template v-if="selectedType == 'editInventories'">
                                        <FormField class="mb-0 mt-2.5">
                                            <div class="mb-2.5 grid grid-cols-3 gap-4">
                                                <FormField class="mb-0!" v-for="inventorySource in inventorySources">
                                                    <FormLabel>
                                                        {{ inventorySource.name }}
                                                    </FormLabel>
                                                    <v-field
                                                        type="text"
                                                        class="flex min-h-9.75 w-full rounded-md border bg-white px-3 py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                                        :class="[errors['variants[variant_' + variant.id + '][inventory_' + inventorySource.id + ']'] ? 'border border-red-500' : '']"
                                                        :name="'variants[variant_' + variant.id + '][inventory_' + inventorySource.id + ']'"
                                                        rules="required|numeric|min:0"
                                                        v-model="variant.inventories[inventorySource.id]"
                                                        :label="inventorySource.name"
                                                    >
                                                    </v-field>

                                                    <v-error-message
                                                        :name="'variants[variant_' + variant.id + '][inventory_' + inventorySource.id + ']'"
                                                        v-slot="{ message }"
                                                    >
                                                        <p class="mt-1 text-xs italic text-red-600">
                                                            {{ message }}
                                                        </p>
                                                    </v-error-message>
                                                </FormField>
    </div>
                                        </FormField>
    </template>

                                    <template v-if="selectedType == 'editSku'">
                                        <FormField class="mb-0 flex-1" :class="{
                                                'max-w-28.75' : selectedType !== 'editSku',
                                                'mb-0!': selectedType === 'editSku'
                                            }">
                                            <div class="relative">
                                                <v-field
                                                    type="text"
                                                    class="flex min-h-9.75 w-full rounded-md border bg-white py-1.5 text-sm font-normal text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300 ltr:pl-2.5 rtl:pr-2.5"
                                                    :class="[errors['variants[variant_' + variant.id + ']'] ? 'border border-red-500' : '']"
                                                    :name="'variants[variant_' + variant.id + ']'"
                                                    ::rules="{ required: true, regex: /^([0-9]*[1-9][0-9]*(\.[0-9]+)?|[0]+\.[0-9]*[1-9][0-9]*)$/ }"
                                                    v-model="variant.sku"
                                                    :label="$t('admin::app.catalog.products.edit.types.configurable.mass-edit.variant-sku')"
                                                    v-slugify
                                                >
                                                </v-field>
                                            </div>

                                            <v-error-message
                                                :name="'variants[variant_' + variant.id + ']'"
                                                v-slot="{ message }"
                                            >
                                                <p class="mt-1 text-xs italic text-red-600">
                                                    {{ message }}
                                                </p>
                                            </v-error-message>
                                        </FormField>
    </template>

                                    <template v-if="selectedType == 'addImages'">
                                        <v-media-images
                                            name="images"
                                            accepted-types=".bmp,.jpeg,.jpg,.png,.webp"
                                            class="mt-2.5"
                                            v-bind:allow-multiple="true"
                                            :uploaded-images="variant.temp_images"
                                        >
                                        </v-media-images>
                                    </template>
                                </div>
                            </template>
                            <!-- Drawer Header -->

                            <!-- Drawer Content -->

                        </Drawer>
    </form>
                </AdminForm>
    </div>
</template>
