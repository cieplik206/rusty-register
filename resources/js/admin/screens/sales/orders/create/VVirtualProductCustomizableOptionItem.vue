<!-- `v-virtual-product-customizable-option-item`, ported from resources/views/admin/sales/orders/create.html -->
<script>
import { defineComponent } from 'vue'

export default defineComponent({
    name: 'VVirtualProductCustomizableOptionItem',
    emits: ['priceUpdated'],

    props: ['option'],

    data: function() {
        return {
            optionItems: [],

            selectedItems: this.canHaveMultiplePrices()  ? [] : null,
        };
    },

    mounted() {
        if (! this.option.customizable_option_prices) {
            return;
        }

        this.optionItems = this.option.customizable_option_prices.map(optionItem => {
            return {
                id: optionItem.id,
                label: optionItem.label,
                price: optionItem.price,
            };
        });
    },

    watch: {
        selectedItems: function (value) {
            let selectedItemValues = Array.isArray(value) ? value : [value];

            let totalPrice = 0;

            for (let item of this.optionItems) {
                switch (this.option.type) {
                    case 'text':
                    case 'textarea':
                    case 'date':
                    case 'datetime':
                    case 'time':
                        if (selectedItemValues[0].length > 0) {
                            totalPrice += parseFloat(item.price);
                        }

                        break;

                    case 'checkbox':
                    case 'radio':
                    case 'select':
                    case 'multiselect':
                        if (selectedItemValues.includes(item.id)) {
                            totalPrice += parseFloat(item.price);
                        }

                        break;

                    case 'file':
                        if (selectedItemValues[0] instanceof File) {
                            totalPrice += parseFloat(item.price);
                        }

                        break;
                }
            }

            this.$emit('priceUpdated', {
                option: this.option,

                totalPrice,
            });
        },
    },

    methods: {
        canHaveMultiplePrices() {
            return ['checkbox', 'multiselect'].includes(this.option.type);
        },

        handleFileChange($event) {
            const selectedFiles = event.target.files;

            this.selectedItems = selectedFiles[0];
        },
    },
})
</script>

<template>
            <div class="border-b border-[#E9E9E9] p-4">
                <FormField>
                    <!-- Text Options -->
                    <template v-if="option.type == 'text'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}

                            <span class="text-black">
                                {{ '+ ' + $admin.formatPrice(option.price) }}
                            </span>
                        </FormLabel>
                        <FormControl type="text" :name="'customizable_options[' + option.id + '][]'" :value="option.id" v-model="selectedItems" :rules="{ 'required': Boolean(option.is_required), 'max': option.max_characters }" :label="option.label" />
    </template>

                    <!-- Textarea Options -->
                    <template v-else-if="option.type == 'textarea'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}

                            <span class="text-black">
                                {{ '+ ' + $admin.formatPrice(option.price) }}
                            </span>
                        </FormLabel>
                        <FormControl type="textarea" :name="'customizable_options[' + option.id + '][]'" :value="option.id" v-model="selectedItems" :rules="{ 'required': Boolean(option.is_required), 'max': option.max_characters }" :label="option.label" />
    </template>

                    <!-- Checkbox Options -->
                    <template v-else-if="option.type == 'checkbox'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}
                        </FormLabel>
                        <div class="grid gap-2">
                            <!-- Options -->
                            <div
                                class="flex select-none items-center gap-x-4"
                                v-for="(item, index) in optionItems"
                            >
                                <FormControl type="checkbox" :name="'customizable_options[' + option.id + '][]'" :value="item.id" :for="'customizable_options[' + option.id + '][' + index + ']'" :id="'customizable_options[' + option.id + '][' + index + ']'" v-model="selectedItems" :rules="{ 'required': Boolean(option.is_required) }" :label="option.label" />
                                <label
                                    class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                                    :for="'customizable_options[' + option.id + '][' + index + ']'"
                                >
                                    {{ item.label }}

                                    <span class="text-black dark:text-white">
                                        {{ '+ ' + $admin.formatPrice(item.price) }}
                                    </span>
                                </label>
                            </div>
                        </div>
                    </template>

                    <!-- Radio Options -->
                    <template v-else-if="option.type == 'radio'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}
                        </FormLabel>
                        <div class="grid gap-2">
                            <!-- "None" radio option for cases where the option is not required. -->
                            <div
                                class="flex select-none gap-x-4"
                                v-if="! Boolean(option.is_required)"
                            >
                                <FormControl type="radio" :name="'customizable_options[' + option.id + '][]'" value="0" :for="'customizable_options[' + option.id + '][' + index + ']'" :id="'customizable_options[' + option.id + '][' + index + ']'" v-model="selectedItems" :rules="{ 'required': Boolean(option.is_required) }" :label="option.label" :checked="true" />
                                <label
                                    class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                                    :for="'customizable_options[' + option.id + '][' + index + ']'"
                                >
                                    {{ $t('admin::app.sales.orders.create.types.virtual.none') }}
    </label>
                            </div>

                            <!-- Options -->
                            <div
                                class="flex select-none items-center gap-x-4"
                                v-for="(item, index) in optionItems"
                            >
                                <FormControl type="radio" :name="'customizable_options[' + option.id + '][]'" :value="item.id" :for="'customizable_options[' + option.id + '][' + index + ']'" :id="'customizable_options[' + option.id + '][' + index + ']'" v-model="selectedItems" :rules="{ 'required': Boolean(option.is_required) }" :label="option.label" />
                                <label
                                    class="cursor-pointer text-sm text-[#6E6E6E] dark:text-gray-300"
                                    :for="'customizable_options[' + option.id + '][' + index + ']'"
                                >
                                    {{ item.label }}

                                    <span class="text-black dark:text-white">
                                        {{ '+ ' + $admin.formatPrice(item.price) }}
                                    </span>
                                </label>
                            </div>
                        </div>
                    </template>

                    <!-- Select Options -->
                    <template v-else-if="option.type == 'select'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}
                        </FormLabel>
                        <FormControl type="select" :name="'customizable_options[' + option.id + '][]'" v-model="selectedItems" :rules="{ 'required': Boolean(option.is_required) }" :label="option.label">
                            <!-- "None" select option for cases where the option is not required. -->
                            <option
                                value="0"
                                v-if="! Boolean(option.is_required)"
                            >
                                {{ $t('admin::app.sales.orders.create.types.virtual.none') }}
    </option>

                            <option
                                v-for="item in optionItems"
                                :value="item.id"
                            >
                                {{ item.label + ' + ' + $admin.formatPrice(item.price) }}
                            </option>
                        </FormControl>
    </template>

                    <!-- Multiselect Options -->
                    <template v-else-if="option.type == 'multiselect'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}
                        </FormLabel>
                        <FormControl type="multiselect" :name="'customizable_options[' + option.id + '][]'" v-model="selectedItems" :rules="{'required': Boolean(option.is_required)}" :label="option.label">
                            <option
                                v-for="item in optionItems"
                                :value="item.id"
                                :selected="value && value.includes(item.id)"
                            >
                                {{ item.label + ' + ' + $admin.formatPrice(item.price) }}
                            </option>
                        </FormControl>
    </template>

                    <!-- Date Field -->
                    <template v-else-if="option.type == 'date'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}

                            <span class="text-black">
                                {{ '+ ' + $admin.formatPrice(option.price) }}
                            </span>
                        </FormLabel>
                        <FormControl type="date" :name="'customizable_options[' + option.id + '][]'" :value="option.id" v-model="selectedItems" :rules="{'required': Boolean(option.is_required)}" :label="option.label" />
    </template>

                    <!-- Datetime Field -->
                    <template v-else-if="option.type == 'datetime'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}

                            <span class="text-black">
                                {{ '+ ' + $admin.formatPrice(option.price) }}
                            </span>
                        </FormLabel>
                        <FormControl type="datetime" :name="'customizable_options[' + option.id + '][]'" :value="option.id" v-model="selectedItems" :rules="{'required': Boolean(option.is_required)}" :label="option.label" />
    </template>

                    <!-- Time Field -->
                    <template v-else-if="option.type == 'time'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}

                            <span class="text-black">
                                {{ '+ ' + $admin.formatPrice(option.price) }}
                            </span>
                        </FormLabel>
                        <v-field
                            type="time"
                            :name="'customizable_options[' + option.id + '][]'"
                            :value="option.id"
                            v-model="selectedItems"
                            :rules="{'required': Boolean(option.is_required)}"
                            :label="option.label"
                        />
                    </template>

                    <!-- File -->
                    <template v-else-if="option.type == 'file'">
                        <FormLabel class="mt-0!" :class="{ 'required': Boolean(option.is_required) }">
                            {{ option.label }}

                            <span class="text-black">
                                {{ '+ ' + $admin.formatPrice(option.price) }}
                            </span>
                        </FormLabel>
                        <v-field
                            type="file"
                            :name="'customizable_options[' + option.id + '][]'"
                            :rules="{'required': Boolean(option.is_required), ...(option.supported_file_extensions && option.supported_file_extensions.length ? {'ext': option.supported_file_extensions.split(',').map(ext => ext.trim())} : {})}"
                            :label="option.label"
                            @change="handleFileChange"
                        >
                        </v-field>
                    </template>

                    <FormError :name="'customizable_options[' + option.id + '][]'" />
    </FormField>
    </div>
</template>
