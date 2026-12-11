<!-- `v-rma-custom-field`, ported from resources/views/admin/sales/rma/custom-fields/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $old, $props } from '@admin/runtime'

export default defineComponent({
    name: 'VRmaCustomField',
    data() {
        return {
            attributeType: `${(((($props().rmaData !== undefined) && !($props().rmaData == null)) && ($props().rmaData?.type !== undefined)) && !($props().rmaData?.type == null) ? $props().rmaData?.type : $old('type'))}`,
            options: ((((($props().rmaData !== undefined) && !($props().rmaData == null)) && ($props().rmaData?.options !== undefined)) && !($props().rmaData?.options == null) ? $props().rmaData?.options : [])) || [{
                option: '',
                value: ''
            }]
        }
    },

    methods: {
        addOption() {
            this.options.push({
                option: '',
                value: ''
            });
        },

        removeOption(index) {
            if (this.options.length > 1) {
                this.options.splice(index, 1);
            }
        },
    }
})
</script>

<template>
                <AdminForm :action="$route('admin.sales.rma.custom_fields.update', $page.props.rmaData?.id)" enctype="multipart/form-data" v-slot="{ meta, errors, setValues, setFieldError }">
                    <div class="flex gap-2.5 mt-3.5">
                        <!-- Input Form -->
                        <div class="flex flex-col gap-2 flex-1 overflow-auto">
                            <div class="flex justify-between items-center">
                                <p class="text-xl text-gray-800 dark:text-white font-bold">
                                    {{ $t('admin::app.sales.rma.custom-field.edit.edit-title') }}
    </p>

                                <div class="flex gap-x-2.5 items-center">
                                    <!-- Cancel Button -->
                                    <a
                                        :href="$route('admin.sales.rma.custom_fields.index')"
                                        class="transparent-button hover:bg-gray-200 dark:hover:bg-gray-800 dark:text-white"
                                    >
                                        {{ $t('admin::app.catalog.attributes.create.back-btn') }}
    </a>

                                    <!-- Save Button -->
                                    <button
                                        type="submit"
                                        class="primary-button"
                                    >
                                        {{ $t('admin::app.sales.rma.all-rma.view.save-btn') }}
    </button>
                                </div>
                            </div>

                            <!-- Channel and Locale Switcher -->
                            <div class="mt-7 flex items-center justify-between gap-4 max-md:flex-wrap">
                                <div class="flex items-center gap-x-1">
                                    <!-- Channel Switcher -->
                                    <Dropdown :class="($len(($core.getAllChannels())) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                                            <button
                                                type="button"
                                                class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                                            >
                                                <span class="icon-store text-2xl"></span>

                                                {{ ($core.getRequestedChannel())?.name }}

                                                <input
                                                    type="hidden"
                                                    name="channel"
                                                    :value="($core.getRequestedChannel())?.code"
                                                />

                                                <span class="icon-sort-down text-2xl"></span>
                                            </button>
                                        </template><template #content>
                                            <template v-for="(channel, idx1) in $values(($core.getAllChannels()))" :key="idx1">
    <a
                                                    :href="`?${$httpBuildQuery({ 'channel': channel?.code, 'locale': ($core.getRequestedLocale())?.code })}`"
                                                    class="flex cursor-pointer gap-2.5 px-5 py-2 text-base hover:bg-gray-100 dark:text-white dark:hover:bg-gray-950"
                                                >
                                                    {{ channel?.name }}
                                                </a>
                                            </template>
    </template>
                                        <!-- Dropdown Toggler -->

                                        <!-- Dropdown Content -->

                                    </Dropdown>
                                    <!-- Locale Switcher -->
                                    <Dropdown :class="($len(($core.getRequestedChannel())?.locales?.()) <= 1 ? 'hidden' : '')" :slot-attrs="{ 'content': { 'class': 'p-0!' } }"><template #toggle>
                                            <button
                                                type="button"
                                                class="transparent-button px-1 py-1.5 hover:bg-gray-200 focus:bg-gray-200 dark:text-white dark:hover:bg-gray-800 dark:focus:bg-gray-800"
                                            >
                                                <span class="icon-language text-2xl"></span>

                                                {{ ($core.getRequestedLocale())?.name }}

                                                <input
                                                    type="hidden"
                                                    name="locale"
                                                    :value="($core.getRequestedLocale())?.code"
                                                />

                                                <span class="icon-sort-down text-2xl"></span>
                                            </button>
                                        </template><template #content>
                                            <template v-for="(locale, idx1) in $values($sort(($core.getRequestedChannel())?.locales, { attribute: 'name' }))" :key="idx1">
    <a
                                                    :href="`?${$httpBuildQuery({ 'channel': ($core.getRequestedChannel())?.code, 'locale': locale?.code })}`"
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

                            <!-- General -->
                            <div class="bg-white dark:bg-gray-900 box-shadow rounded-sm">
                                <div class="flex justify-between items-center p-1.5">
                                    <p class="p-2.5 text-gray-800 dark:text-white text-base font-semibold">
                                        {{ $t('admin::app.catalog.attributes.create.general') }}
    </p>
                                </div>

                                <div class="px-4 pb-4">

                                    <!-- Status -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.marketing.promotions.cart-rules.create.status') }}
    </FormLabel>
                                        <FormControl type="switch" name="status" value="1" :label="$t('admin::app.marketing.promotions.cart-rules.create.status')" :checked="$truthy((($truthy($old('status')) ? $old('status') : $page.props.rmaData?.status)))" />
                                        <FormError control-name="status" />
    </FormField>
                                    <!-- Label -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.attributes.create.label') }}
    </FormLabel>
                                        <FormControl type="text" name="label" rules="required" :value="(((($page.props.rmaData !== undefined) && !($page.props.rmaData == null)) && ($page.props.rmaData?.label !== undefined)) && !($page.props.rmaData?.label == null) ? $page.props.rmaData?.label : $old('label'))" :label="$t('admin::app.catalog.attributes.create.label')" :placeholder="$t('admin::app.catalog.attributes.create.label')" />
                                        <FormError control-name="label" />
    </FormField>
                                    <!-- Code -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.attributes.index.datagrid.code') }}
    </FormLabel>
                                        <v-field
                                            type="text"
                                            name="code"
                                            rules="required"
                                            :value="(((($page.props.rmaData !== undefined) && !($page.props.rmaData == null)) && ($page.props.rmaData?.code !== undefined)) && !($page.props.rmaData?.code == null) ? $page.props.rmaData?.code : $old('code'))"
                                            v-slot="{ field }"
                                            :label="$t('admin::app.catalog.attributes.index.datagrid.code')"
                                        >
                                            <input
                                                type="text"
                                                id="code"
                                                class="flex w-full min-h-9.75 py-2 px-3 border rounded-md text-sm text-gray-600 dark:text-gray-300 transition-all hover:border-gray-400 dark:hover:border-gray-400 dark:focus:border-gray-400 focus:border-gray-400 dark:bg-gray-900 dark:border-gray-800"
                                                name="slug"
                                                v-bind="field"
                                                :placeholder="$t('admin::app.catalog.attributes.index.datagrid.code')"
                                                v-code
                                            >
                                        </v-field>

                                        <FormError control-name="code" />
    </FormField>
                                    <!-- Position -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.attributes.create.position') }}
    </FormLabel>
                                        <FormControl type="text" name="position" rules="required" :value="(((($page.props.rmaData !== undefined) && !($page.props.rmaData == null)) && ($page.props.rmaData?.position !== undefined)) && !($page.props.rmaData?.position == null) ? $page.props.rmaData?.position : $old('position'))" :label="$t('admin::app.catalog.attributes.create.position')" :placeholder="$t('admin::app.catalog.attributes.create.position')" />
                                        <FormError control-name="position" />
    </FormField>
                                                                    <!-- Type -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.catalog.attributes.index.datagrid.type') }}
    </FormLabel>
                                        <FormControl type="select" id="type" class="cursor-pointer" name="type" rules="required" v-model="attributeType" :value="$old('type')" :label="$t('admin::app.catalog.attributes.index.datagrid.type')">
                                            <!-- Here! All Needed types are defined -->
                                            <template v-for="(type, idx1) in $values(['text', 'textarea', 'date', 'select', 'multiselect', 'checkbox', 'radio'])" :key="idx1">
    <template v-if="type == 'radio'">
    <option value="radio">
                                                        {{ $t('admin::app.catalog.products.edit.types.bundle.update-create.radio') }}
    </option>
                                                </template><template v-else>
    <option
                                                        :value="type"
                                                        v-bind="$attrString((type == 'text' ? 'selected' : ''))"
                                                    >
                                                        {{ $t($cat('admin::app.catalog.attributes.create.', type)) }}
    </option>
                                                </template>
    </template>
    </FormControl>
                                        <FormError control-name="type" />
    </FormField>
                                    <hr v-if="attributeType == 'select' || attributeType == 'multiselect' || attributeType == 'checkbox' || attributeType == 'radio'"/>

                                    <div v-if="attributeType == 'select' || attributeType == 'multiselect' || attributeType == 'checkbox' || attributeType == 'radio'" class="gap-4 mt-2">

                                        <div
                                            v-for="(option, index) in options"
                                            :key="index"
                                            class="flex gap-4"
                                        >
                                            <!-- Option Input -->
                                            <FormField class="w-full">
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.catalog.attributes.create.options') }}
    </FormLabel>
                                                <v-field
                                                    type="text"
                                                    :name="'options[' + index + ']'"
                                                    rules="required"
                                                    v-model="option.option"
                                                    :value="option.name"
                                                    v-slot="{ field }"
                                                    :label="$t('admin::app.catalog.attributes.create.options')"
                                                >
                                                    <input
                                                        type="text"
                                                        :id="'options[' + index + ']'"
                                                        :class="[errors[`${'name'}`] ? 'border border-red-600 hover:border-red-600' : '']"
                                                        class="flex w-full min-h-9.75 py-2 px-3 border rounded-md text-sm text-gray-600 dark:text-gray-300 transition-all hover:border-gray-400 dark:hover:border-gray-400 focus:border-gray-400 dark:focus:border-gray-400 dark:bg-gray-900 dark:border-gray-800"
                                                        :name="'options[' + index + ']'"
                                                        v-bind="field"
                                                        :placeholder="$t('admin::app.catalog.attributes.create.options')"
                                                    >
                                                </v-field>

                                                <v-error-message
                                                    :name="'options[' + index + ']'"
                                                    v-slot="{ message }"
                                                >
                                                    <p
                                                        class="mt-1 text-red-600 text-xs italic"
                                                        v-text="message"
                                                    >
                                                    </p>
                                                </v-error-message>
                                            </FormField>
                                            <!-- Value Input -->
                                            <FormField class="w-full">
                                                <FormLabel class="required">
                                                    {{ $t('admin::app.appearance.sections.edit.value-input') }}
    </FormLabel>
                                                <v-field
                                                    type="text"
                                                    :name="'value[' + index + ']'"
                                                    rules="required"
                                                    v-model="option.value"
                                                    :value="option.value"
                                                    v-slot="{ field }"
                                                    :label="$t('admin::app.appearance.sections.edit.value-input')"
                                                >
                                                    <input
                                                        type="text"
                                                        :id="'value[' + index + ']'"
                                                        :class="[errors[`${'name'}`] ? 'border border-red-600 hover:border-red-600' : '']"
                                                        class="flex w-full min-h-9.75 py-2 px-3 border rounded-md text-sm text-gray-600 dark:text-gray-300 transition-all hover:border-gray-400 dark:hover:border-gray-400 focus:border-gray-400 dark:focus:border-gray-400 dark:bg-gray-900 dark:border-gray-800"
                                                        :name="'value[' + index + ']'"
                                                        v-bind="field"
                                                        :placeholder="$t('admin::app.appearance.sections.edit.value-input')"
                                                    >
                                                </v-field>

                                                <v-error-message
                                                    :name="'value[' + index + ']'"
                                                    v-slot="{ message }"
                                                >
                                                    <p
                                                        class="mt-1 text-red-600 text-xs italic"
                                                        v-text="message"
                                                    >
                                                    </p>
                                                </v-error-message>
                                            </FormField>
                                            <span
                                                class="icon-delete text-2xl mt-8 cursor-pointer"
                                                @click="removeOption(index)"
                                                v-if="options.length > 1"
                                            >
                                            </span>
                                        </div>
                                    </div>

                                    <!-- Add Option Button -->
                                    <div v-if="attributeType == 'select' || attributeType == 'multiselect' || attributeType == 'checkbox' || attributeType == 'radio'" class="flex justify-start">
                                        <button
                                            type="button"
                                            class="secondary-button"
                                            @click="addOption()"
                                        >
                                            {{ $t('admin::app.catalog.products.edit.types.bundle.add-btn') }}
    </button>
                                    </div>
                                </div>

                                <hr/>

                                <!-- Validation -->
                                <div class="flex justify-between items-center p-1.5">
                                    <p class="p-2.5 text-gray-800 dark:text-white text-base font-semibold">
                                        {{ $t('admin::app.catalog.attributes.create.validations') }}
    </p>
                                </div>

                                <div class="px-4 pb-4">
                                    <!-- Input Validation -->
                                    <div v-if="attributeType == 'text'">
                                        <FormField>
                                            <FormLabel>
                                                {{ $t('admin::app.catalog.attributes.create.input-validation') }}
    </FormLabel>
                                            <FormControl type="select" id="input_validation" class="cursor-pointer" name="input_validation" :value="(((($page.props.rmaData !== undefined) && !($page.props.rmaData == null)) && ($page.props.rmaData?.input_validation !== undefined)) && !($page.props.rmaData?.input_validation == null) ? $page.props.rmaData?.input_validation : $old('input_validation'))" :label="$t('admin::app.catalog.attributes.create.input-validation')">
                                                <template v-for="(type, idx1) in $values(['numeric', 'email', 'decimal', 'url'])" :key="idx1">
    <option :value="type">
                                                        {{ $t($cat('admin::app.catalog.attributes.create.', type)) }}
    </option>
                                                </template>
    </FormControl>
                                            <FormError control-name="input_validation" />
    </FormField>
    </div>

                                    <!-- Is Required -->
                                    <FormField class="flex gap-2.5 items-center mb-2!">
                                        <FormControl type="checkbox" id="is_required" name="is_required" value="1" for="is_required" :checked="$truthy((($old('is_required') ?? $page.props.rmaData?.is_required)))" />
                                        <label
                                            class="text-xs text-gray-600 dark:text-gray-300 font-medium cursor-pointer"
                                            for="is_required"
                                        >
                                            {{ $t('admin::app.catalog.attributes.edit.is-required') }}
    </label>
                                    </FormField>
    </div>
                            </div>
                        </div>
                    </div>
                </AdminForm>        
</template>
