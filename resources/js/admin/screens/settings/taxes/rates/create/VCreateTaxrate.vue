<!-- `v-create-taxrate`, ported from resources/views/admin/settings/taxes/rates/create.html -->
<script>
import { defineComponent } from 'vue'
import { $core, $old } from '@admin/runtime'

export default defineComponent({
    name: 'VCreateTaxrate',
    data() {
        return {
            is_zip: false,

            country: $old('country', ''),

            state: $old('state', ''),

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
                <!-- Tax Rates information's -->
                <div class="mt-3.5 flex gap-2.5 max-xl:flex-wrap">
                    <!-- Left Component -->
                    <div class="flex flex-1 flex-col gap-2 max-xl:flex-auto">
                        <div class="box-shadow rounded-sm bg-white p-4 dark:bg-gray-900">
                            <p class="mb-4 text-base font-semibold text-gray-800 dark:text-white">
                                {{ $t('admin::app.settings.taxes.rates.create.general') }}
    </p>

                            <!-- Identifier -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.taxes.rates.create.identifier') }}
    </FormLabel>
                                <FormControl type="text" name="identifier" rules="required" :value="$old('identifier')" :label="$t('admin::app.settings.taxes.rates.create.identifier')" :placeholder="$t('admin::app.settings.taxes.rates.create.identifier')" />
                                <FormError control-name="identifier" />
    </FormField>
                            <!-- Country -->
                            <FormField>
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.taxes.rates.create.country') }}
    </FormLabel>
                                <FormControl type="select" name="country" rules="required" :value="$old('country')" v-model="country" :label="$t('admin::app.settings.taxes.rates.create.country')" :placeholder="$t('admin::app.settings.taxes.rates.create.country')">
                                    <!-- Default Option -->
                                    <option value="">
                                        {{ $t('admin::app.settings.taxes.rates.create.select-country') }}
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
                                        {{ $t('admin::app.settings.taxes.rates.create.state') }}
    </FormLabel>
                                    <FormControl type="select" name="state" :value="$old('state')" v-model="state" :label="$t('admin::app.settings.taxes.rates.create.state')" :placeholder="$t('admin::app.settings.taxes.rates.create.state')">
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
                                        {{ $t('admin::app.settings.taxes.rates.create.state') }}
    </FormLabel>
                                    <FormControl type="text" name="state" :value="$old('state')" :label="$t('admin::app.settings.taxes.rates.create.state')" :placeholder="$t('admin::app.settings.taxes.rates.create.state')" />
                                    <FormError control-name="state" />
    </template>
                            </FormField>
                            <!-- Tax Rate -->
                            <FormField class="mb-0!">
                                <FormLabel class="required">
                                    {{ $t('admin::app.settings.taxes.rates.create.tax-rate') }}
    </FormLabel>
                                <FormControl type="text" name="tax_rate" :value="$old('tax_rate')" :label="$t('admin::app.settings.taxes.rates.create.tax-rate')" :placeholder="$t('admin::app.settings.taxes.rates.create.tax-rate')" />
                                <FormError control-name="tax_rate" />
    </FormField>
    </div>
                    </div>

                    <!-- Right Component -->
                    <div class="flex w-90 max-w-full flex-col gap-2 max-md:w-full">
                        <Accordion><template #header>
                                <p class="p-2.5 text-base font-semibold text-gray-800 dark:text-white">
                                    {{ $t('admin::app.settings.taxes.rates.create.settings') }}
    </p>
                            </template><template #content>
                                <!-- Enable Zip Range -->
                                <FormField>
                                    <FormLabel>
                                        {{ $t('admin::app.settings.taxes.rates.create.is-zip') }}
    </FormLabel>
                                    <FormControl type="switch" name="is_zip" :value="1" v-model="is_zip" :label="$t('admin::app.settings.taxes.rates.create.is-zip')" :placeholder="$t('admin::app.settings.taxes.rates.create.is-zip')" />
                                    <FormError control-name="is_zip" />
    </FormField>
                                <!-- Zip Code -->
                                <FormField v-if="! is_zip" class="mb-0!">
                                    <FormLabel>
                                        {{ $t('admin::app.settings.taxes.rates.create.zip-code') }}
    </FormLabel>
                                    <FormControl type="text" name="zip_code" :value="$old('zip_code')" :label="$t('admin::app.settings.taxes.rates.create.zip-code')" :placeholder="$t('admin::app.settings.taxes.rates.create.zip-code')" />
                                    <FormError control-name="zip_code" />
    </FormField>
                                <div v-if="is_zip">
                                    <!-- Zip From -->
                                    <FormField>
                                        <FormLabel class="required">
                                            {{ $t('admin::app.settings.taxes.rates.create.zip-from') }}
    </FormLabel>
                                        <FormControl type="text" name="zip_from" rules="required" :value="$old('zip_from')" :label="$t('admin::app.settings.taxes.rates.create.zip-from')" :placeholder="$t('admin::app.settings.taxes.rates.create.zip-from')" />
                                        <FormError control-name="zip_from" />
    </FormField>
                                    <!-- Zip To -->
                                    <FormField class="mb-0!">
                                        <FormLabel class="required">
                                            {{ $t('admin::app.settings.taxes.rates.create.zip-to') }}
    </FormLabel>
                                        <FormControl type="text" name="zip_to" rules="required" :value="$old('zip_to')" :label="$t('admin::app.settings.taxes.rates.create.zip-to')" :placeholder="$t('admin::app.settings.taxes.rates.create.zip-to')" />
                                        <FormError control-name="zip_to" />
    </FormField>
    </div>
                            </template>

                        </Accordion>
    </div>
                </div>
</template>
