<!-- `v-edit-taxrate`, ported from resources/views/admin/settings/taxes/rates/edit.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $old, $props } from '@admin/runtime'

export default defineComponent({
    name: 'VEditTaxrate',
    data() {
        return {
            country: `${($old('country') ?? $props().taxRate?.country)}`,

            state: `${($old('state') ?? $props().taxRate?.state)}`,

            countryStates: ($core.groupedStatesByCountries())                    }
    },

    methods: {
        haveStates: function () {
            /*
            * The double negation operator is used to convert the value to a boolean. 
            * It ensures that the final result is a boolean value, 
            * true if the array has a length greater than 0, and otherwise false.
            */
            return !!this.countryStates[this.country]?.length;
        },
    }
})
</script>

<template>
                <!-- Tax Rates Information's -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left component -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.settings.taxes.rates.create.general') }}
    </p>

                            <!-- Identifier -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.taxes.rates.edit.identifier') }}
    </FormLabel>
                                <FormControl type="text" name="identifier" rules="required" :value="($truthy($old('identifier')) ? $old('identifier') : $page.props.taxRate?.identifier)" :label="$t('admin::app.settings.taxes.rates.edit.identifier')" :placeholder="$t('admin::app.settings.taxes.rates.edit.identifier')" />
                                <FormError control-name="identifier" />
    </FormField>
                            <!-- Country -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.taxes.rates.edit.country') }}
    </FormLabel>
                                <FormControl type="select" name="country" rules="required" :value="$old('country')" v-model="country" :label="$t('admin::app.settings.taxes.rates.edit.country')" :placeholder="$t('admin::app.settings.taxes.rates.edit.country')">
                                    <option value="">
                                        {{ $t('admin::app.settings.taxes.rates.edit.select-country') }}
    </option>

                                    <template v-for="(country, idx1) in $values($core.countries())" :key="idx1">
    <option :value="country?.code">
                                            {{ country?.name }}
                                        </option>
                                    </template>
    </FormControl>
                                <FormError control-name="country" />
    </FormField>
                            <!-- State -->
                            <FormField>
                                <!-- Country Have States -->
                                <template v-if="haveStates()">
                                    <FormLabel>
                                        {{ $t('admin::app.settings.taxes.rates.edit.state') }}
    </FormLabel>
                                        <FormControl type="select" name="state" :value="$old('state')" v-model="state" :label="$t('admin::app.settings.taxes.rates.edit.state')" :placeholder="$t('admin::app.settings.taxes.rates.edit.state')">
                                            <option value="">
                                                {{ $t('admin::app.settings.taxes.rates.edit.select-state') }}
    </option>

                                            <option
                                                v-for='(state, index) in countryStates[country]'
                                                :value="state.code"
                                            >
                                                {{ state.default_name }}
                                            </option>
                                        </FormControl>
                                    <FormError control-name="state" />
    </template>

                                <!-- Country Have not States -->
                                <template v-else>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.taxes.rates.edit.state') }}
    </FormLabel>
                                    <FormControl type="text" name="state" :value="($old('state') ?? $page.props.taxRate?.state)" :label="$t('admin::app.settings.taxes.rates.edit.state')" :placeholder="$t('admin::app.settings.taxes.rates.edit.state')" />
                                    <FormError control-name="state" />
    </template>
                            </FormField>
                            <!-- Tax Rate -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.taxes.rates.edit.tax-rate') }}
    </FormLabel>
                                <FormControl type="text" name="tax_rate" rules="required|decimal|min:0|max:100" :value="($truthy($old('tax_rate')) ? $old('tax_rate') : $page.props.taxRate?.tax_rate)" :label="$t('admin::app.settings.taxes.rates.edit.tax-rate')" :placeholder="$t('admin::app.settings.taxes.rates.edit.tax-rate')" />
                                <FormError control-name="tax_rate" />
    </FormField>
    </div>
                    </div>

                    <!-- Right sub-component -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-sm:w-full">

                        <!-- Basic Settings -->
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.taxes.rates.edit.settings') }}
    </p>
                            </template><template #content>
                                <template v-if="$truthy($page.props.taxRate?.is_zip)">
    <!-- Is Zip -->
                                    <FormControl type="hidden" name="is_zip" :value="$page.props.taxRate?.is_zip" />
                                    <!-- Zip From -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.settings.taxes.rates.edit.zip-from') }}
    </FormLabel>
                                        <FormControl type="text" name="zip_from" rules="required" :value="($truthy($old('zip_form')) ? $old('zip_form') : $page.props.taxRate?.zip_from)" :label="$t('admin::app.settings.taxes.rates.edit.zip-from')" :placeholder="$t('admin::app.settings.taxes.rates.edit.zip-from')" />
                                        <FormError class="mt-1" control-name="zip_from" />
    </FormField>
                                    <!-- Zip To -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.settings.taxes.rates.edit.zip-to') }}
    </FormLabel>
                                        <FormControl type="text" name="zip_to" :value="($truthy($old('zip_form')) ? $old('zip_form') : $page.props.taxRate?.zip_to)" rules="required" :label="$t('admin::app.settings.taxes.rates.edit.zip-to')" :placeholder="$t('admin::app.settings.taxes.rates.edit.zip-to')" />
                                        <FormError class="mt-1" control-name="zip_to" />
    </FormField>
                                </template><template v-else>
    <!-- Zip Code -->
                                    <FormField class="mb-0!">
                                        <FormLabel>
                                            {{ $t('admin::app.settings.taxes.rates.edit.zip-code') }}
    </FormLabel>
                                        <FormControl type="text" name="zip_code" :value="($truthy($old('zip_code')) ? $old('zip_code') : $page.props.taxRate?.zip_code)" :label="$t('admin::app.settings.taxes.rates.edit.zip-code')" :placeholder="$t('admin::app.settings.taxes.rates.edit.zip-code')" />
                                        <FormError control-name="zip_code" />
    </FormField>
    </template>
    </template>

                        </Accordion>

                    </div>
                </div>
</template>
