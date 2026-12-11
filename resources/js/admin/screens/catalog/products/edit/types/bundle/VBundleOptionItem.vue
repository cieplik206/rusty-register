<!-- `v-bundle-option-item`, ported from resources/views/admin/catalog/products/edit/types/bundle.html -->
<script>
import { defineComponent } from 'vue'
import { $t } from '@admin/runtime'

export default defineComponent({
    name: 'VBundleOptionItem',
    props: ['index', 'option', 'errors'],

    emits: ['onEdit', 'onRemove'],

    data() {
        return {
            types: {
                select: {
                    key: 'select',
                    title: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.select.title')}`,
                    info: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.select.info')}`
                },

                radio: {
                    key: 'radio',
                    title: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.radio.title')}`,
                    info: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.radio.info')}`
                },

                multiselect: {
                    key: 'multiselect',
                    title: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.multiselect.title')}`,
                    info: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.multiselect.info')}`
                },

                checkbox: {
                    key: 'checkbox',
                    title: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.checkbox.title')}`,
                    info: `${$t('admin::app.catalog.products.edit.types.bundle.option.types.checkbox.info')}`
                }
            },
        }
    },

    computed: {
        addedProductIds() {
            return this.option.bundle_option_products.map(productOption => productOption.product.id);
        }
    },

    methods: {
        edit() {
            this.$emit('onEdit', this.option);
        },

        remove() {
            this.$emit('onRemove', this.option);
        },

        addSelected(selectedProducts) {
            selectedProducts.forEach((product) => {
                this.option.bundle_option_products.push({
                    id: 'product_' + this.option.bundle_option_products.length,
                    qty: 1,
                    is_default: 0,
                    product: product,
                });
            });
        },

        removeProduct(product) {
            this.$emitter.emit('open-confirm-modal', {
                agree: () => {
                    let index = this.option.bundle_option_products.indexOf(product);

                    this.option.bundle_option_products.splice(index, 1);
                }
            });
        },

        updateIsDefault: function(updatedProductOption) {
            this.option.bundle_option_products.forEach((productOption) => {
                if (
                    this.option.type == 'radio'
                    || this.option.type == 'select'
                ) {
                    productOption.is_default = productOption.product.id == updatedProductOption.product.id ? 1 : 0;
                } else {
                    if (productOption.product.id == updatedProductOption.product.id) {
                        productOption.is_default = productOption.is_default ? 0 : 1;
                    }
                }
            });
        }
    }
})
</script>

<template>
            <!-- Panel -->
            <div>
                <!-- Hidden Inputs -->
                <input
                    type="hidden"
                    :name="'bundle_options[' + option.id + `][${$page.props.currentLocale?.code}][label]`"
                    :value="option.label"
                />

                <input
                    type="hidden"
                    :name="'bundle_options[' + option.id + '][type]'"
                    :value="option.type"
                />

                <input
                    type="hidden"
                    :name="'bundle_options[' + option.id + '][is_required]'"
                    :value="option.is_required"
                />

                <input
                    type="hidden"
                    :name="'bundle_options[' + option.id + '][sort_order]'"
                    :value="index"
                />

                <!-- Panel Header -->
                <div class="mb-2.5 flex justify-between gap-5 p-4">
                    <div class="flex flex-col gap-2">
                        <p
                            class="text-base font-semibold text-gray-800 dark:text-white"
                            :class="{'required': option.is_required == 1}"
                        >
                            {{ (index + 1) + '. ' + option.label + ' - ' + types[option.type].title }}
                        </p>

                        <p class="text-xs font-medium text-gray-500 dark:text-gray-300">
                            {{ types[option.type].info }}
                        </p>
                    </div>

                    <!-- Add Button -->
                    <div class="flex items-center gap-x-5">
                        <p
                            class="cursor-pointer font-semibold text-blue-600 transition-all hover:underline"
                            @click="$refs['productSearch' + option.id].openDrawer()"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.add-btn') }}
    </p>

                        <p
                            class="cursor-pointer font-semibold text-blue-600 transition-all hover:underline"
                            @click="edit"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.edit-btn') }}
    </p>

                        <p
                            class="cursor-pointer font-semibold text-red-600 transition-all hover:underline"
                            @click="remove"
                        >
                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.delete-btn') }}
    </p>
                    </div>
                </div>

                <!-- Panel Content -->
                <div
                    class="grid"
                    v-if="option.bundle_option_products.length"
                >
                    <!-- Draggable Products -->
                    <draggable
                        ghost-class="draggable-ghost"
                        v-bind="{animation: 200}"
                        handle=".icon-drag"
                        :list="option.bundle_option_products"
                        item-key="id"
                    >
                        <template #item="{ element, index }">
                            <div class="flex justify-between gap-2.5 border-b border-slate-300 p-4 dark:border-gray-800">
                                <!-- Information -->
                                <div class="flex gap-2.5">
                                    <!-- Drag Icon -->
                                    <div>
                                        <i class="icon-drag cursor-grab text-xl transition-all hover:text-gray-700 dark:text-gray-300"></i>
                                    </div>

                                    <!-- Is Default Option -->
                                    <div>
                                        <input
                                            :type="[option.type == 'checkbox' || option.type == 'multiselect' ? 'checkbox' : 'radio']"
                                            :id="'bundle_options[' + option.id + '][products][' + element.id + '][is_default]'"
                                            class="peer sr-only"
                                            :name="'bundle_options[' + option.id + '][products][' + element.id + '][is_default]'"
                                            :value="element.is_default"
                                            :checked="element.is_default"
                                            @change="updateIsDefault(element)"
                                        />

                                        <label
                                            class="cursor-pointer text-2xl peer-checked:text-blue-600"
                                            :class="[option.type == 'checkbox' || option.type == 'multiselect' ? 'icon-uncheckbox  peer-checked:icon-checked' : 'icon-radio-normal peer-checked:icon-radio-selected']"
                                            :for="'bundle_options[' + option.id + '][products][' + element.id + '][is_default]'"
                                        >
                                        </label>
                                    </div>

                                    <!-- Image -->
                                    <div
                                        class="relative h-15 max-h-15 w-full max-w-15 overflow-hidden rounded-sm"
                                        :class="{'overflow-hidden rounded-sm border border-dashed border-gray-300 dark:border-gray-800 dark:mix-blend-exclusion dark:invert': ! element.product.images.length}"
                                    >
                                        <template v-if="! element.product.images.length">
                                            <img :src="$asset('images/product-placeholders/front.svg')">

                                            <p class="absolute bottom-1.5 w-full text-center text-[6px] font-semibold text-gray-400">
                                                {{ $t('admin::app.catalog.products.edit.types.bundle.image-placeholder') }}
    </p>
                                        </template>

                                        <template v-else>
                                            <img :src="element.product.images[0].url">
                                        </template>
                                    </div>

                                    <!-- Details -->
                                    <div class="grid place-content-start gap-1.5">
                                        <p class="text-base font-semibold text-gray-800 dark:text-white">
                                            {{ element.product.name }}
                                        </p>

                                        <p class="text-gray-600 dark:text-gray-300">
                                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.sku').replace(':sku', element.product.sku) }}
                                        </p>
                                    </div>
                                </div>

                                <!-- Actions -->
                                <div class="grid place-content-start gap-1 ltr:text-right rtl:text-left">
                                    <p class="font-semibold text-gray-800 dark:text-white">
                                        {{ $admin.formatPrice(element.product.price) }}
                                    </p>

                                    <!-- Hidden Input -->
                                    <input
                                        type="hidden"
                                        :name="'bundle_options[' + option.id + '][products][' + element.id + '][product_id]'"
                                        :value="element.product.id"
                                    />

                                    <input
                                        type="hidden"
                                        :name="'bundle_options[' + option.id + '][products][' + element.id + '][sort_order]'"
                                        :value="index"
                                    />

                                    <FormField class="mb-0!">
                                        <FormLabel class="required block!">
                                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.default-qty') }}
    </FormLabel>
                                        <v-field
                                            type="text"
                                            :name="'bundle_options[' + option.id + '][products][' + element.id + '][qty]'"
                                            v-model="element.qty"
                                            class="min-h-9.75 w-21.5 rounded-md border px-3 py-2 text-sm text-gray-600 transition-all hover:border-gray-400 dark:border-gray-800 dark:bg-gray-900 dark:text-gray-300"
                                            :class="[errors['bundle_options[' + option.id + '][products][' + element.id + '][qty]'] ? 'border border-red-600 hover:border-red-600' : '']"
                                            rules="required|numeric|min_value:1"
                                            :label="$t('admin::app.catalog.products.edit.types.bundle.option.default-qty')"
                                        ></v-field>

                                        <v-error-message
                                            :name="'bundle_options[' + option.id + '][products][' + element.id + '][qty]'"
                                            v-slot="{ message }"
                                        >
                                            <p class="mt-1 text-xs italic text-red-600">
                                                {{ message }}
                                            </p>
                                        </v-error-message>
                                    </FormField>
                                    <p
                                        class="cursor-pointer text-red-600 transition-all hover:underline"
                                        @click="removeProduct(element)"
                                    >
                                        {{ $t('admin::app.catalog.products.edit.types.bundle.option.delete-btn') }}
    </p>
                                </div>
                            </div>
                        </template>
                    </draggable>
                </div>

                <!-- For Empty Option -->
                <div
                    class="grid justify-center justify-items-center gap-3.5 px-2.5 py-10"
                    v-else
                >
                    <!-- Placeholder Image -->
                    <img
                        :src="$asset('images/icon-add-product.svg')"
                        class="h-20 w-20 dark:mix-blend-exclusion dark:invert"
                    />

                    <!-- Add Variants Information -->
                    <div class="flex flex-col items-center gap-1.5">
                        <p class="text-base font-semibold text-gray-400">
                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.empty-title') }}
    </p>

                        <p class="text-gray-400">
                            {{ $t('admin::app.catalog.products.edit.types.bundle.option.empty-info') }}
    </p>
                    </div>

                    <div
                        class="secondary-button text-sm"
                        @click="$refs['productSearch' + option.id].openDrawer()"
                    >
                        {{ $t('admin::app.catalog.products.edit.types.bundle.option.add-btn') }}
    </div>
                </div>

                <!-- Product Search Blade Component -->
                <ProductSearch :ref="'productSearch' + option.id" :added-product-ids="addedProductIds" :query-params="{type: 'simple', exclude_customizable_products: 1}" @onProductAdded="addSelected($event)" />
    </div>
</template>
